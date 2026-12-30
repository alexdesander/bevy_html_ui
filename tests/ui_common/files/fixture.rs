//! `.expected` files: what Chromium built for a case.
//!
//! ```text
//! # chromium 158.0.8127.36 viewport 800x600
//! html @ 0 0 800 600                    a node, with the boxes it has
//!   | color: rgb(0, 0, 0)               a computed value of that node
//!   body @ 8 8 784 18.5
//!     "two lines" @ 8 8 24 10; 8 18 30 10
//! ? body                                a selector, then its matches
//! 0/1
//! ? [x
//! ! invalid                             a selector that Chromium rejects
//! at 10 20.5: 0/1/0 0/1 0               a point, and the elements there
//! steps:                                then the steps, see `step_record`
//! ```
//!
//! The parts come in this order, and all but the tree may be missing.

use std::{fs, path::Path};

use super::{
    NodePath, StepRecord, case_name,
    node_path::{read_path, read_paths},
    tree_paths,
};

/// The line before the steps of a fixture.
pub const STEPS: &str = "steps:";

/// The content of an `.expected` file.
#[derive(Clone, PartialEq, Debug)]
pub struct Fixture {
    /// Chromium's version number, such as `158.0.8127.36`.
    pub version: String,
    /// The nodes in tree order.
    pub nodes: Vec<FixtureNode>,
    pub selectors: Vec<FixtureSelector>,
    pub points: Vec<FixturePoint>,
    /// What happened after the load, then after each step of the `.input`
    /// file. Empty for a case without one.
    pub steps: Vec<StepRecord>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct FixtureNode {
    /// How deep the node is in the tree. `html` has depth 0.
    pub depth: usize,
    /// The node as `bevy_html_ui::dump::tree` prints it, not indented.
    pub line: String,
    /// The border box of an element that has one: x, y, width and height.
    pub rect: Option<[f32; 4]>,
    /// The boxes of a text node, one per line fragment.
    pub fragments: Vec<[f32; 4]>,
    /// The computed values of the properties in the `.props` file.
    pub props: Vec<(String, String)>,
}

/// A selector of the `.selectors` file, and what `querySelectorAll` returned
/// for it.
#[derive(Clone, PartialEq, Debug)]
pub struct FixtureSelector {
    pub selector: String,
    /// The matches in tree order. `None` if Chromium rejected the selector.
    pub matches: Option<Vec<NodePath>>,
}

/// A point of the `.points` file, and what `elementsFromPoint` returned for
/// it.
#[derive(Clone, PartialEq, Debug)]
pub struct FixturePoint {
    /// In CSS px from the origin of the document.
    pub x: f32,
    pub y: f32,
    /// The elements there, topmost first.
    pub elements: Vec<NodePath>,
}

/// The first line of a fixture recorded with Chromium `version`.
pub fn fixture_header(version: &str) -> String {
    format!("# chromium {version} viewport 800x600")
}

impl Fixture {
    /// The fixture recorded for `case`, or a message that there is none to
    /// compare with.
    pub fn of(case: &Path) -> Result<Fixture, String> {
        let name = case_name(case);
        let path = case.with_extension("expected");
        if !path.exists() {
            return Err(format!(
                "{name}: no fixture; record it (see tests/ui/README.md)"
            ));
        }
        fs::read_to_string(path)
            .map_err(|error| error.to_string())
            .and_then(|text| Fixture::parse(&text))
            .map_err(|error| format!("{name}: the fixture cannot be read ({error}); record it"))
    }

    pub fn parse(text: &str) -> Result<Fixture, String> {
        let mut lines = text.lines().zip(1..);
        let header = lines.next().map_or("", |(line, _)| line);
        let version = header
            .strip_prefix("# chromium ")
            .and_then(|rest| rest.split(' ').next())
            .filter(|version| header == fixture_header(version))
            .ok_or_else(|| format!("line 1: bad header `{header}`"))?
            .to_owned();
        let mut fixture = Fixture {
            version,
            nodes: Vec::new(),
            selectors: Vec::new(),
            points: Vec::new(),
            steps: Vec::new(),
        };
        let mut in_steps = false;
        for (line, number) in lines {
            if in_steps {
                StepRecord::parse_line(&mut fixture.steps, line)
                    .map_err(|error| format!("line {number}: {error}"))?;
            } else if line == STEPS {
                in_steps = true;
            } else {
                fixture
                    .parse_line(line)
                    .ok_or_else(|| format!("line {number}: cannot read `{line}`"))?;
            }
        }
        Ok(fixture)
    }

    /// Reads a line before the steps. `None` if it is malformed or not where
    /// such a line may be.
    fn parse_line(&mut self, line: &str) -> Option<()> {
        if let Some(point) = line.strip_prefix("at ") {
            self.points.push(FixturePoint::parse(point)?);
        } else if !self.points.is_empty() {
            return None;
        } else if let Some(selector) = line.strip_prefix("? ") {
            self.selectors.push(FixtureSelector {
                selector: selector.to_owned(),
                matches: Some(Vec::new()),
            });
        } else if let Some(selector) = self.selectors.last_mut() {
            selector.parse_match(line)?;
        } else if let Some(prop) = line.trim_start().strip_prefix("| ") {
            let (name, value) = prop.split_once(": ")?;
            let node = self.nodes.last_mut()?;
            node.props.push((name.to_owned(), value.to_owned()));
        } else {
            self.nodes.push(FixtureNode::parse(line)?);
        }
        Some(())
    }

    /// The number of the line that holds node `index`. For the number of
    /// nodes, it is the line after the tree.
    pub fn line_number(&self, index: usize) -> usize {
        2 + self.nodes[..index]
            .iter()
            .map(|node| 1 + node.props.len())
            .sum::<usize>()
    }

    /// The path of each node, sorted as [`tree_paths`] gives them.
    pub fn paths(&self) -> Vec<NodePath> {
        let depths: Vec<usize> = self.nodes.iter().map(|node| node.depth).collect();
        tree_paths(&depths)
    }
}

impl FixtureNode {
    /// Reads an indented line of the tree.
    fn parse(line: &str) -> Option<FixtureNode> {
        let content = line.trim_start_matches(' ');
        let indent = line.len() - content.len();
        if !indent.is_multiple_of(2) || content.is_empty() {
            return None;
        }
        let (tree, boxes) = match boxes_start(content) {
            Some(at) => (&content[..at], Some(&content[at + 3..])),
            None => (content, None),
        };
        let mut node = FixtureNode {
            depth: indent / 2,
            line: tree.to_owned(),
            rect: None,
            fragments: Vec::new(),
            props: Vec::new(),
        };
        if let Some(boxes) = boxes {
            let mut rects = boxes.split("; ").map(read_rect);
            if node.is_text() {
                node.fragments = rects.collect::<Option<_>>()?;
            } else {
                node.rect = Some(rects.next()??);
                if rects.next().is_some() {
                    return None;
                }
            }
        }
        Some(node)
    }

    pub fn is_text(&self) -> bool {
        self.line.starts_with('"')
    }
}

/// The index of the ` @ ` before the boxes of a line. One in quotes or after
/// a backslash belongs to the text or to a name.
fn boxes_start(content: &str) -> Option<usize> {
    let (mut quoted, mut escaped) = (false, false);
    for (at, char) in content.char_indices() {
        match char {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            ' ' if !quoted && content[at..].starts_with(" @ ") => return Some(at),
            _ => {}
        }
    }
    None
}

/// Reads `x y width height`.
fn read_rect(text: &str) -> Option<[f32; 4]> {
    let numbers: Vec<f32> = text
        .split(' ')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    numbers.try_into().ok()
}

impl FixtureSelector {
    /// Reads a line below the selector: one match, or that it is invalid.
    fn parse_match(&mut self, line: &str) -> Option<()> {
        let matches = self.matches.as_mut()?;
        if line == "! invalid" && matches.is_empty() {
            self.matches = None;
        } else {
            matches.push(read_path(line)?);
        }
        Some(())
    }
}

impl FixturePoint {
    /// Reads a point such as `10 20.5: 0/1/0 0/1 0`.
    pub(super) fn parse(text: &str) -> Option<FixturePoint> {
        let (at, elements) = text.split_once(':')?;
        let (x, y) = at.split_once(' ')?;
        Some(FixturePoint {
            x: x.parse().ok()?,
            y: y.parse().ok()?,
            elements: read_paths(elements)?,
        })
    }
}
