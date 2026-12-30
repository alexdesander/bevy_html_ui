//! The state of a form control after a step.

use super::{
    NodePath,
    node_path::read_path,
    text::{finite, unquote},
};

/// An `input`, `textarea`, `select` or `progress`, as its line in a fixture:
///
/// ```text
/// control 0/1/1 checked true indeterminate false value "on"
/// control 0/1/3 selection 1 3 backward scrollLeft 0 value "a \"b\""
/// ```
///
/// The value comes last. The other parts are there only for the kinds of
/// controls that have them.
#[derive(Clone, PartialEq, Debug)]
pub struct ControlRecord {
    pub element: NodePath,
    /// For checkboxes and radio buttons.
    pub checked: Option<bool>,
    /// For checkboxes.
    pub indeterminate: Option<bool>,
    /// For selects. -1 if no option is selected.
    pub selected_index: Option<i64>,
    /// For text fields, while they have focus.
    pub selection: Option<TextSelection>,
    /// For text fields, in CSS px.
    pub scroll_left: Option<f32>,
    /// `value`. That of a progress is the number as JavaScript prints it.
    pub value: String,
}

/// `selectionStart`, `selectionEnd` and `selectionDirection`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TextSelection {
    pub start: u32,
    pub end: u32,
    pub direction: SelectionDirection,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectionDirection {
    Forward,
    Backward,
    None,
}

impl ControlRecord {
    /// Reads the line after `control `. `None` if it is malformed or names a
    /// part twice.
    pub(super) fn parse(text: &str) -> Option<ControlRecord> {
        let (parts, quoted) = text.split_once(" value \"")?;
        let mut words = parts.split(' ');
        let mut record = ControlRecord {
            element: read_path(words.next()?)?,
            checked: None,
            indeterminate: None,
            selected_index: None,
            selection: None,
            scroll_left: None,
            value: unquote(quoted.strip_suffix('"')?)?,
        };
        while let Some(part) = words.next() {
            let value = words.next()?;
            match part {
                "checked" => set_once(&mut record.checked, value.parse().ok()?)?,
                "indeterminate" => set_once(&mut record.indeterminate, value.parse().ok()?)?,
                "selectedIndex" => set_once(&mut record.selected_index, value.parse().ok()?)?,
                "selection" => {
                    let selection = TextSelection {
                        start: value.parse().ok()?,
                        end: words.next()?.parse().ok()?,
                        direction: SelectionDirection::parse(words.next()?)?,
                    };
                    set_once(&mut record.selection, selection)?;
                }
                "scrollLeft" => set_once(&mut record.scroll_left, finite(value)?)?,
                _ => return None,
            }
        }
        Some(record)
    }
}

/// Fills `slot`. `None` if it was filled before.
fn set_once<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    slot.replace(value).is_none().then_some(())
}

impl SelectionDirection {
    fn parse(text: &str) -> Option<SelectionDirection> {
        match text {
            "forward" => Some(SelectionDirection::Forward),
            "backward" => Some(SelectionDirection::Backward),
            "none" => Some(SelectionDirection::None),
            _ => None,
        }
    }
}
