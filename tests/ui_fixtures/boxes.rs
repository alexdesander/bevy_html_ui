//! The border boxes of elements and the line boxes of text.

use std::path::Path;

use bevy_html_ui::{Document, Rect, dump};

use crate::{
    nodes::{read_back, same_nodes},
    report::Report,
    ui_common::{
        AhemFonts, Difference, Fixture, Kind, case_name, cases, cases_dir, exceptions,
        styled_document,
    },
};

/// The groups whose cases exist for their boxes, with how many cases each
/// must have.
///
/// The cases of `fonts`, `generated`, `img`, `inline` and `paint` lay text
/// out in Ahem. Those of the other groups have no text, so that every size
/// comes from CSS.
const BOX_GROUPS: [(&str, usize); 20] = [
    ("block", 40),
    ("controls", 3),
    ("flex", 60),
    ("fonts", 1),
    ("generated", 20),
    ("img", 25),
    ("inline", 50),
    ("paint", 40),
    ("pictures-boxes", 20),
    ("pictures-boxes-2x", 9),
    ("pictures-controls", 5),
    ("pictures-controls-2x", 5),
    ("pictures-text-fields", 2),
    ("positioned", 30),
    ("scroll", 6),
    ("scrollbar-parts", 3),
    ("text-fields", 11),
    ("text-fields-ime", 9),
    ("textarea", 32),
    ("viewport-bars", 9),
];

/// The cases of the group `interact` that exist for their boxes. They show
/// the room that scrollbars take.
const INTERACT_BOX_CASES: [&str; 2] = [
    "webkit-scrollbar-sizes",
    "overflow-scroll-takes-layout-space",
];

/// How far a number may be off, in CSS px. Chromium lays out in 64ths of a px.
pub const BOX_TOLERANCE: f32 = 1.0 / 64.0;

#[test]
fn every_border_box_is_within_a_64th_of_chromiums() {
    let mut report = Report::new(Kind::Box);
    let mut total = 0;
    let mut fonts = AhemFonts::new();
    for (group, least) in BOX_GROUPS {
        let cases = cases(group);
        if cases.len() < least {
            report.failures.push(format!(
                "group {group} has {} cases, fewer than {least}",
                cases.len()
            ));
        }
        total += cases.len();
        for case in &cases {
            report.add(check_boxes(case, &mut fonts));
        }
    }
    for name in INTERACT_BOX_CASES {
        let case = cases_dir().join(format!("interact/{name}.html"));
        total += 1;
        report.add(check_boxes(&case, &mut fonts));
    }
    let exceptions = exceptions();
    let mut excepted: Vec<&str> = exceptions
        .lines()
        .filter_map(|line| line.strip_prefix("box "))
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    excepted.sort_unstable();
    excepted.dedup();
    if excepted.len() * 20 > total {
        report.failures.push(format!(
            "{} of the {total} cases of the box groups have exceptions, more than 5%",
            excepted.len()
        ));
    }
    report.finish();
}

/// Compares the border box of every element and the line boxes of every text
/// with Chromium's.
fn check_boxes(case: &Path, fonts: &mut AhemFonts) -> Result<Vec<Difference>, String> {
    let name = case_name(case);
    let fixture = Fixture::of(case)?;
    let mut document = styled_document(case)?;
    document.update_layout(&mut fonts.env());
    let dump = read_back(&name, &dump::boxes(&document))?;
    check_box_models(&name, &document, &dump)?;
    let mut differences = Vec::new();
    for node in same_nodes(&fixture, &dump) {
        let (expected, actual) = if node.expected.is_text() {
            (
                node.expected.fragments.as_slice(),
                node.actual.fragments.as_slice(),
            )
        } else {
            (node.expected.rect.as_slice(), node.actual.rect.as_slice())
        };
        if !close(expected, actual) {
            differences.push(Difference {
                case: name.clone(),
                message: format!(
                    "{name}: line {} of the fixture (node {} {}) differs:\n  chromium: {}\n  ours:     {}",
                    fixture.line_number(node.index),
                    node.path,
                    node.expected.line,
                    rects_text(expected),
                    rects_text(actual)
                ),
                path: node.path,
            });
        }
    }
    Ok(differences)
}

/// Checks that the fragments of each element's box model together have the
/// border box in `dump`, which is then compared with Chromium's.
fn check_box_models(name: &str, document: &Document, dump: &Fixture) -> Result<(), String> {
    let dom = document.dom();
    for (node, dumped) in dom.descendants(dom.root()).zip(&dump.nodes) {
        if dom.tag(node).is_none() {
            continue;
        }
        let bounds = document
            .box_model(node, None)
            .into_iter()
            .flat_map(|model| model.fragments)
            .map(|fragment| fragment.border)
            .reduce(bounds_of)
            .map(|rect| [rect.x, rect.y, rect.width, rect.height]);
        if !close(dumped.rect.as_slice(), bounds.as_slice()) {
            return Err(format!(
                "{name}: {} has inspected bounds {bounds:?}, expected {:?}",
                dumped.line, dumped.rect
            ));
        }
    }
    Ok(())
}

/// The smallest rectangle around both. An empty one counts only if both are
/// empty.
fn bounds_of(a: Rect, b: Rect) -> Rect {
    let is_empty = |rect: Rect| rect.width <= 0.0 || rect.height <= 0.0;
    if is_empty(b) {
        return a;
    }
    if is_empty(a) {
        return b;
    }
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

/// Whether both lists are equal up to [`BOX_TOLERANCE`].
fn close(expected: &[[f32; 4]], actual: &[[f32; 4]]) -> bool {
    expected.len() == actual.len()
        && expected
            .as_flattened()
            .iter()
            .zip(actual.as_flattened())
            .all(|(expected, actual)| (expected - actual).abs() <= BOX_TOLERANCE)
}

fn rects_text(rects: &[[f32; 4]]) -> String {
    if rects.is_empty() {
        return "no box".to_owned();
    }
    let rects: Vec<String> = rects
        .iter()
        .map(|[x, y, width, height]| format!("{x} {y} {width} {height}"))
        .collect();
    rects.join("; ")
}
