//! What Chromium did after the load of a case, and after each step of its
//! `.input` file.
//!
//! ```text
//! - click 10 20 1
//!   event pointerdown 0/1/0
//!   :hover 0 0/1 0/1/0
//!   :active
//!   :focus
//!   :focus-visible
//!   :focus-within
//!   activeElement 0/1
//!   offset viewport 0 40
//!   at 0/1/0 0/1 0
//!   point 5 60: 0/1 0
//!   | 0/1 opacity: 0.5
//!   :checked 0/1/1
//!   :disabled
//!   :enabled 0/1/1
//!   :placeholder-shown
//!   :indeterminate
//!   :read-write
//!   :open
//!   control 0/1/1 checked true indeterminate false value "on"
//! ```
//!
//! | Line | When it is there |
//! | --- | --- |
//! | `- load` | first, for the state after the load |
//! | the states to `:focus-within`, `activeElement` | always |
//! | `offset` | for each scrolled box |
//! | `at` | after a step with a position |
//! | `point` | for each point of the `.points` file |
//! | `\|` | for each element and property of the `.props` file |
//! | the states from `:checked` on | in a case with an `input`, `textarea`, `select` or `progress` |
//! | `control` | for each of those elements |

use std::fmt;

use super::{
    ControlRecord, FixturePoint, InputStep, NodePath,
    node_path::{read_path, read_paths},
    path_text,
    text::{finite, unquote},
};

/// One block of the steps. Elements are listed in tree order, except where a
/// field says otherwise.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct StepRecord {
    /// `None` for the state after the load.
    pub step: Option<InputStep>,
    /// The events in the order they were sent, without the `mouse*` events.
    pub events: Vec<RecordedEvent>,
    pub hover: Vec<NodePath>,
    pub active: Vec<NodePath>,
    pub focus: Vec<NodePath>,
    pub focus_visible: Vec<NodePath>,
    pub focus_within: Vec<NodePath>,
    /// `document.activeElement`. `None` if it is null.
    pub active_element: Option<NodePath>,
    /// The offsets of the scrolled boxes, the viewport first.
    pub offsets: Vec<ScrollOffset>,
    /// The elements at the position of the step, topmost first.
    pub at: Option<Vec<NodePath>>,
    /// The elements at each point of the `.points` file.
    pub points: Vec<FixturePoint>,
    /// The computed values of the `.props` file, element by element.
    pub props: Vec<StepProp>,
    pub checked: Vec<NodePath>,
    pub disabled: Vec<NodePath>,
    pub enabled: Vec<NodePath>,
    pub placeholder_shown: Vec<NodePath>,
    pub indeterminate: Vec<NodePath>,
    pub read_write: Vec<NodePath>,
    pub open: Vec<NodePath>,
    /// The state of each form control.
    pub controls: Vec<ControlRecord>,
}

/// An event that Chromium sent.
#[derive(Clone, PartialEq, Debug)]
pub struct RecordedEvent {
    /// The type, such as `pointerdown`.
    pub kind: String,
    pub target: EventTarget,
    /// The `data` of a composition event, and of an `input` event in a case
    /// with IME steps.
    pub data: Option<String>,
    /// The `isComposing` of an `input` event in a case with IME steps.
    pub composing: Option<bool>,
    /// What only the events of transitions and animations tell.
    pub motion: Option<RecordedMotion>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EventTarget {
    Window,
    Document,
    Element(NodePath),
}

#[derive(Clone, PartialEq, Debug)]
pub struct RecordedMotion {
    /// `propertyName` or `animationName`.
    pub name: String,
    /// `elapsedTime`, in seconds.
    pub elapsed: f32,
    /// `pseudoElement`, such as `::before`. `None` if it is empty.
    pub pseudo: Option<String>,
}

/// The types of the events that have a [`RecordedMotion`].
const MOTION_EVENTS: [&str; 8] = [
    "transitionrun",
    "transitionstart",
    "transitionend",
    "transitioncancel",
    "animationstart",
    "animationiteration",
    "animationend",
    "animationcancel",
];

/// A computed value.
#[derive(Clone, PartialEq, Debug)]
pub struct StepProp {
    pub element: NodePath,
    /// The property as the `.props` file names it, such as `opacity` or
    /// `::before color`.
    pub name: String,
    pub value: String,
}

/// The scroll offset of a scrolled box, in CSS px.
#[derive(Clone, PartialEq, Debug)]
pub struct ScrollOffset {
    /// `None` for the viewport.
    pub element: Option<NodePath>,
    pub x: f32,
    pub y: f32,
}

impl StepRecord {
    /// Reads a line of the steps: the first of a new record, or one that
    /// belongs to the last record.
    pub(super) fn parse_line(steps: &mut Vec<StepRecord>, line: &str) -> Result<(), String> {
        if let Some(step) = line.strip_prefix("- ") {
            let step = match step {
                "load" => None,
                step => Some(InputStep::parse(step)?),
            };
            steps.push(StepRecord {
                step,
                ..StepRecord::default()
            });
            return Ok(());
        }
        steps
            .last_mut()
            .and_then(|record| record.parse_content(line.strip_prefix("  ")?))
            .ok_or_else(|| format!("cannot read `{line}` in the steps"))
    }

    /// Reads a line below the step, without its indentation.
    fn parse_content(&mut self, content: &str) -> Option<()> {
        let (word, rest) = content.split_once(' ').unwrap_or((content, ""));
        if let Some(elements) = self.state_mut(word) {
            *elements = read_paths(rest)?;
            return Some(());
        }
        match word {
            "event" => self.events.push(RecordedEvent::parse(rest)?),
            "activeElement" => {
                self.active_element = match rest {
                    "none" => None,
                    _ => Some(read_path(rest)?),
                }
            }
            "offset" => self.offsets.push(ScrollOffset::parse(rest)?),
            "at" => self.at = Some(read_paths(rest)?),
            "point" => self.points.push(FixturePoint::parse(rest)?),
            "|" => self.props.push(StepProp::parse(rest)?),
            "control" => self.controls.push(ControlRecord::parse(rest)?),
            _ => return None,
        }
        Some(())
    }

    /// The elements that match `pseudo_class`, if a fixture lists them.
    fn state_mut(&mut self, pseudo_class: &str) -> Option<&mut Vec<NodePath>> {
        Some(match pseudo_class {
            ":hover" => &mut self.hover,
            ":active" => &mut self.active,
            ":focus" => &mut self.focus,
            ":focus-visible" => &mut self.focus_visible,
            ":focus-within" => &mut self.focus_within,
            ":checked" => &mut self.checked,
            ":disabled" => &mut self.disabled,
            ":enabled" => &mut self.enabled,
            ":placeholder-shown" => &mut self.placeholder_shown,
            ":indeterminate" => &mut self.indeterminate,
            ":read-write" => &mut self.read_write,
            ":open" => &mut self.open,
            _ => return None,
        })
    }
}

impl RecordedEvent {
    /// Reads an event in one of these forms:
    ///
    /// ```text
    /// click 0/1
    /// animationend 0/1 fade 1 ::before
    /// compositionupdate 0/1 data "ka"
    /// input 0/1 isComposing true data "ka"
    /// ```
    fn parse(text: &str) -> Option<RecordedEvent> {
        let kind = text.split(' ').next()?;
        let (text, data, composing) = match kind {
            "compositionstart" | "compositionupdate" | "compositionend" => {
                let (text, data) = text.split_once(" data ")?;
                (text, Some(read_quoted(data)?), None)
            }
            "input" if text.contains(" isComposing ") => {
                let (text, data) = text.split_once(" data ")?;
                let (text, composing) = text.split_once(" isComposing ")?;
                let data = match data {
                    "null" => None,
                    data => Some(read_quoted(data)?),
                };
                (text, data, Some(composing.parse().ok()?))
            }
            _ => (text, None, None),
        };
        let words: Vec<&str> = text.split(' ').collect();
        let (target, motion) = match words[..] {
            [_, target] if !MOTION_EVENTS.contains(&kind) => (target, None),
            [_, target, ref motion @ ..] if MOTION_EVENTS.contains(&kind) => {
                (target, Some(RecordedMotion::parse(motion)?))
            }
            _ => return None,
        };
        Some(RecordedEvent {
            kind: kind.to_owned(),
            target: EventTarget::parse(target)?,
            data,
            composing,
            motion,
        })
    }
}

/// Reads text in quotes.
fn read_quoted(text: &str) -> Option<String> {
    unquote(text.strip_prefix('"')?.strip_suffix('"')?)
}

impl RecordedMotion {
    /// Reads a name, a time and perhaps a pseudo-element.
    fn parse(words: &[&str]) -> Option<RecordedMotion> {
        let (name, elapsed, pseudo) = match *words {
            [name, elapsed] => (name, elapsed, None),
            [name, elapsed, pseudo] if pseudo.starts_with("::") => (name, elapsed, Some(pseudo)),
            _ => return None,
        };
        Some(RecordedMotion {
            name: name.to_owned(),
            elapsed: finite(elapsed)?,
            pseudo: pseudo.map(str::to_owned),
        })
    }
}

impl EventTarget {
    fn parse(text: &str) -> Option<EventTarget> {
        match text {
            "window" => Some(EventTarget::Window),
            "document" => Some(EventTarget::Document),
            _ => read_path(text).map(EventTarget::Element),
        }
    }
}

impl fmt::Display for EventTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EventTarget::Window => f.write_str("window"),
            EventTarget::Document => f.write_str("document"),
            EventTarget::Element(path) => f.write_str(&path_text(path)),
        }
    }
}

impl StepProp {
    /// Reads `<path> <property>: <value>`.
    fn parse(text: &str) -> Option<StepProp> {
        let (element, prop) = text.split_once(' ')?;
        let (name, value) = prop.split_once(": ")?;
        Some(StepProp {
            element: read_path(element)?,
            name: name.to_owned(),
            value: value.to_owned(),
        })
    }
}

impl ScrollOffset {
    /// Reads `<path> <x> <y>`, with `viewport` for the viewport's path.
    fn parse(text: &str) -> Option<ScrollOffset> {
        let words: Vec<&str> = text.split(' ').collect();
        let [element, x, y] = words[..] else {
            return None;
        };
        Some(ScrollOffset {
            element: match element {
                "viewport" => None,
                _ => Some(read_path(element)?),
            },
            x: finite(x)?,
            y: finite(y)?,
        })
    }
}
