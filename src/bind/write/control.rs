//! The control side of a two-way binding: what a control writes, and how it
//! shows a value of the data.

use super::WriteValue;
use crate::{ControlKind, Dom, ElementState, NodeId, controls::parse_number};

/// What the control `node` writes at its `input` event. `None` for an
/// unchecked radio, which leaves the write to the checked one of its group,
/// and for a control that has no two-way bindings.
pub(in crate::bind) fn value_of(dom: &Dom, node: NodeId) -> Option<WriteValue> {
    let value = dom.value(node);
    Some(match dom.control_kind(node)? {
        ControlKind::Text | ControlKind::Textarea | ControlKind::Password => {
            WriteValue::Typed(value?)
        }
        ControlKind::Range => WriteValue::Number(parse_number(&value?)?),
        ControlKind::Checkbox => WriteValue::Bool(dom.checked(node)),
        ControlKind::Radio if dom.checked(node) => WriteValue::Text(value?),
        ControlKind::Select => WriteValue::Text(value?),
        _ => return None,
    })
}

/// A value of the data for a control's `data-value`.
pub(in crate::bind) struct DataValue<'v> {
    pub(in crate::bind) text: &'v str,
    /// Whether the data holds a number or null, whose text a number that is
    /// being typed can differ from.
    pub(in crate::bind) numeric: bool,
    /// The text that the binding showed before. `None` if it showed nothing
    /// yet.
    pub(in crate::bind) previous: Option<&'v str>,
}

/// Shows `new` in the control `node`, which fires no event.
///
/// A text field keeps its selection where the new text allows. A field in
/// which someone types a number is left alone, see [`keeps_typed_number`].
pub(in crate::bind) fn show_value(dom: &mut Dom, node: NodeId, new: DataValue<'_>) {
    let current = dom.value(node).unwrap_or_default();
    if current == new.text {
        return;
    }
    if !dom.control_kind(node).is_some_and(ControlKind::is_text) {
        dom.set_value(node, new.text);
        return;
    }
    if new.numeric
        && dom.state(node).contains(ElementState::FOCUS)
        && keeps_typed_number(&current, &new)
    {
        return;
    }
    // The selection is kept, but a composition ends. `set_value` ends the
    // undo history.
    dom.interrupt_composition(node);
    let selection = dom
        .editor(node)
        .map(|editor| (editor.caret, editor.anchor, editor.affinity));
    dom.set_value(node, new.text);
    if let (Some((caret, anchor, affinity)), Some(value)) = (selection, dom.value(node))
        && let Some(editor) = dom.editor_mut(node)
    {
        (editor.caret, editor.anchor, editor.affinity) = (caret, anchor, affinity);
        editor.clamp(&value);
    }
}

/// Whether the text `typed` into a focused field stays although the data
/// shows as another text.
///
/// It stays if it reads as the same number, so that `1.50` does not turn
/// into `1.5`. It also stays while it does not read as a number yet, unless
/// the data changed.
fn keeps_typed_number(typed: &str, new: &DataValue<'_>) -> bool {
    let number = parse_number(new.text);
    match parse_number(typed) {
        Some(typed) => number == Some(typed),
        None => (number.is_some() || new.text.is_empty()) && new.previous == Some(new.text),
    }
}

/// Checks or unchecks the checkbox or radio `node`, which fires no event.
pub(in crate::bind) fn show_checked(dom: &mut Dom, node: NodeId, on: bool) {
    if dom.checked(node) != on {
        dom.set_checked(node, on);
    }
}

/// Checks the radio `node` if its value is `value`, and unchecks it
/// otherwise.
pub(in crate::bind) fn show_radio(dom: &mut Dom, node: NodeId, value: Option<&str>) {
    let on = value.is_some_and(|value| dom.value(node).as_deref() == Some(value));
    show_checked(dom, node, on);
}
