//! Form controls: which elements are one, and the value, the checkedness and
//! the state flags that HTML gives them.
//!
//! A control keeps its state beside its element in the [`Dom`]. Changes from
//! Rust fire no events, as changes from a script do in a browser.
//!
//! # Values
//!
//! The current value of a text field or range comes from its content or its
//! `value` attribute until the user or Rust changes it. It is then *dirty*,
//! and the attribute does not move it any more. Checkedness and an option's
//! selectedness have a dirty flag of their own.
//!
//! - A single-line input loses the line breaks of its value.
//! - A range clamps its value to `min` and `max` and snaps it to `step`, as
//!   Chromium does.
//! - A change of `type` between text, password and range keeps a dirty value
//!   and sanitizes it for the new kind. Any other change drops it.
//!
//! # Groups
//!
//! - Radio buttons with the same non-empty `name` in the document form a
//!   group. Checking one unchecks the others. While none is checked, all of
//!   them are `:indeterminate`. A radio outside of the document is a group of
//!   its own.
//! - A `select` has one selected `option` among its children: the last one
//!   with `selected`, else the first that is not disabled. This holds when
//!   options come, go or change their `selected` attribute. Rust can also
//!   leave none selected, with [`Dom::set_selected_index`] or
//!   [`Dom::set_value`].
//!
//! # State flags
//!
//! `DISABLED`, `CHECKED`, `INDETERMINATE`, `PLACEHOLDER_SHOWN` and
//! `READ_WRITE` of [`ElementState`] follow from the attributes and the state
//! above, and `OPEN` from the picker of a select. They change only here.
//!
//! # Files
//!
//! | File | What it holds |
//! | --- | --- |
//! | `value` | the current value, read and set |
//! | `text_field` | the editing state of text fields and their selection |
//! | `editor` | what typing and the editing keys do, with undo |
//! | `range` | bounds and steps of ranges, and how far a progress is |
//! | `number` | numbers as HTML reads and JavaScript prints them |
//! | `checked` | checkboxes and radios |
//! | `radio` | radio groups |
//! | `select` | options, the selected one and the picker |
//! | `flags` | the state flags of a control |
//! | `changes` | what a change of the tree does to its controls |
//! | `look` | what a control shows, for the later stages |
//! | `palette` | the colors of the default look |

mod changes;
mod checked;
pub(crate) mod editor;
mod flags;
mod look;
mod number;
pub(crate) mod palette;
mod radio;
mod range;
mod select;
#[cfg(test)]
mod tests;
mod text_field;
mod value;

pub(crate) use look::ControlLook;
pub(crate) use number::{format_number, parse_number};
pub(crate) use radio::Radios;
pub(crate) use range::{Progress, RangeStep, progress};

use crate::{Dom, ElementState, NodeId};
use editor::Editor;

/// What kind of form control an element is. The tag tells, and for an
/// `input` its `type`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ControlKind {
    /// `<button>`.
    Button,
    /// `<input type="text">`, also without a `type` and for a `type` HTML
    /// does not know.
    Text,
    /// `<textarea>`.
    Textarea,
    /// `<input type="password">`.
    Password,
    /// `<input type="checkbox">`.
    Checkbox,
    /// `<input type="radio">`.
    Radio,
    /// `<input type="range">`.
    Range,
    /// `<select>`.
    Select,
    /// `<option>`.
    Option,
    /// `<progress>`.
    Progress,
    /// `<label>`.
    Label,
}

/// The `input` types that the parser accepts.
pub(crate) const INPUT_TYPES: [&str; 5] = ["text", "password", "checkbox", "radio", "range"];

impl ControlKind {
    /// The kind of an element with the tag `tag`, in lowercase, and the
    /// `type` attribute `input_type`. `None` if it is no control.
    pub(crate) fn of(tag: &str, input_type: Option<&str>) -> Option<ControlKind> {
        Some(match tag {
            "button" => ControlKind::Button,
            "textarea" => ControlKind::Textarea,
            "select" => ControlKind::Select,
            "option" => ControlKind::Option,
            "progress" => ControlKind::Progress,
            "label" => ControlKind::Label,
            "input" => ControlKind::of_input(input_type.unwrap_or_default()),
            _ => return None,
        })
    }

    fn of_input(input_type: &str) -> ControlKind {
        let is = |name: &str| input_type.eq_ignore_ascii_case(name);
        if is("password") {
            ControlKind::Password
        } else if is("checkbox") {
            ControlKind::Checkbox
        } else if is("radio") {
            ControlKind::Radio
        } else if is("range") {
            ControlKind::Range
        } else {
            // HTML's default for a missing or unknown type.
            ControlKind::Text
        }
    }

    /// Whether `:enabled` and `:disabled` apply to it.
    pub(crate) fn can_be_disabled(self) -> bool {
        !matches!(self, ControlKind::Progress | ControlKind::Label)
    }

    /// Whether it is a text field, of one line or more.
    pub(crate) fn is_text(self) -> bool {
        self.is_single_line() || self == ControlKind::Textarea
    }

    /// Whether it is a text field of one line.
    pub(crate) fn is_single_line(self) -> bool {
        matches!(self, ControlKind::Text | ControlKind::Password)
    }

    /// Whether it can be checked.
    fn is_checkable(self) -> bool {
        matches!(self, ControlKind::Checkbox | ControlKind::Radio)
    }

    /// Whether its element is an atomic inline even with `display: inline`,
    /// as Chromium's controls are.
    pub(crate) fn is_atomic(self) -> bool {
        !matches!(self, ControlKind::Option | ControlKind::Label)
    }

    /// Whether a label can be the label of it: whether it is one of HTML's
    /// labelable elements.
    fn is_labelable(self) -> bool {
        !matches!(self, ControlKind::Option | ControlKind::Label)
    }
}

/// The state a control keeps beside its element.
#[derive(Clone, Debug)]
pub(crate) struct Control {
    kind: ControlKind,
    /// The current value of a text field or range, once it is dirty.
    value: Option<String>,
    checked: bool,
    /// Whether the `checked` attribute has lost its effect.
    checked_dirty: bool,
    indeterminate: bool,
    /// Whether an option is selected.
    selected: bool,
    /// Whether the `selected` attribute has lost its effect.
    selected_dirty: bool,
    /// The slot of a select's selected option.
    selected_option: Option<u32>,
    /// The editing state of a text field.
    editor: Editor,
}

impl Dom {
    /// The kind of control that `node` is, if it is one.
    pub fn control_kind(&self, node: NodeId) -> Option<ControlKind> {
        self.control(node).map(|control| control.kind)
    }

    /// The state of a new control of `kind` without attributes, and the
    /// flags its element starts with.
    pub(crate) fn new_control(kind: ControlKind) -> (Box<Control>, ElementState) {
        let control = Control {
            kind,
            value: None,
            checked: false,
            checked_dirty: false,
            indeterminate: false,
            selected: false,
            selected_dirty: false,
            selected_option: None,
            editor: Editor::default(),
        };
        let flags = match kind {
            ControlKind::Text | ControlKind::Textarea | ControlKind::Password => {
                ElementState::READ_WRITE
            }
            ControlKind::Radio | ControlKind::Progress => ElementState::INDETERMINATE,
            _ => ElementState::empty(),
        };
        (Box::new(control), flags)
    }

    /// The control that the label `label` belongs to: the element that its
    /// `for` attribute names, or without one its first labelable descendant.
    pub(crate) fn labeled_control(&self, label: NodeId) -> Option<NodeId> {
        if self.control_kind(label) != Some(ControlKind::Label) {
            return None;
        }
        let labelable = |&node: &NodeId| {
            self.control_kind(node)
                .is_some_and(ControlKind::is_labelable)
        };
        match self.attribute(label, "for") {
            Some(id) => self.element_by_id(id).filter(labelable),
            None => self.descendants(label).find(labelable),
        }
    }
}
