//! The current value of a control, as HTML's `value` property gives and
//! takes it.

use super::{
    ControlKind,
    number::format_number,
    range::{Range, progress},
    text_field::{normalize_lines, sanitize_text},
};
use crate::{Dom, NodeId};

impl Dom {
    /// The current value of a control, as HTML's `value` gives it:
    ///
    /// | Control | Value |
    /// | --- | --- |
    /// | text field | its text |
    /// | range | the number in its shortest form |
    /// | checkbox, radio | the `value` attribute, or `"on"` |
    /// | button | the `value` attribute, or empty |
    /// | option | the `value` attribute, or its text without surrounding and repeated white space |
    /// | select | the value of the selected option, or empty if none is selected |
    /// | progress | the number, 0 while it is indeterminate |
    ///
    /// `None` for a label and for what is no control.
    pub fn value(&self, node: NodeId) -> Option<String> {
        let control = self.control(node)?;
        Some(match control.kind {
            ControlKind::Text | ControlKind::Textarea | ControlKind::Password => {
                match &control.value {
                    Some(value) => value.clone(),
                    None => self.default_text(node, control.kind),
                }
            }
            ControlKind::Range => {
                let value = control.value.as_deref();
                let value = value.or_else(|| self.attribute(node, "value"));
                format_number(Range::of(self, node).sanitize(value))
            }
            ControlKind::Checkbox | ControlKind::Radio => {
                self.attribute(node, "value").unwrap_or("on").to_owned()
            }
            ControlKind::Button => self.attribute(node, "value").unwrap_or_default().to_owned(),
            ControlKind::Option => self.option_value(node),
            ControlKind::Select => self
                .selected_option(node)
                .map(|option| self.option_value(option))
                .unwrap_or_default(),
            ControlKind::Progress => format_number(progress(self, node).value),
            ControlKind::Label => return None,
        })
    }

    /// The value of a text field that is not dirty.
    fn default_text(&self, field: NodeId, kind: ControlKind) -> String {
        if kind == ControlKind::Textarea {
            let text: String = self
                .children(field)
                .filter_map(|child| self.text(child))
                .collect();
            normalize_lines(&text)
        } else {
            sanitize_text(self.attribute(field, "value").unwrap_or_default())
        }
    }

    /// Sets the current value of a control, as setting HTML's `value` does:
    ///
    /// - A text field takes the text and clears its undo history. A textarea
    ///   turns line breaks into line feeds, and an input drops them.
    ///   `maxlength` does not cut the text.
    /// - A range takes the number, clamped and snapped.
    /// - A checkbox, radio, button, option or progress gets it as its `value`
    ///   attribute.
    /// - A select selects its first option with that value, or none if no
    ///   option has it.
    ///
    /// Fires no event. Returns false, and changes nothing, for a label and
    /// for what is no control.
    pub fn set_value(&mut self, node: NodeId, value: &str) -> bool {
        let Some(kind) = self.control_kind(node) else {
            return false;
        };
        match kind {
            ControlKind::Text | ControlKind::Textarea | ControlKind::Password => {
                self.set_text_value(node, kind, value);
            }
            ControlKind::Range => {
                let value = Range::of(self, node).sanitize(Some(value));
                self.set_dirty_value(node, format_number(value));
            }
            ControlKind::Checkbox
            | ControlKind::Radio
            | ControlKind::Button
            | ControlKind::Option
            | ControlKind::Progress => {
                return self.set_attribute(node, "value", value).is_ok();
            }
            ControlKind::Select => {
                let found = self
                    .options(node)
                    .position(|option| self.option_value(option) == value);
                self.select_option(node, found);
            }
            ControlKind::Label => return false,
        }
        true
    }

    fn set_text_value(&mut self, field: NodeId, kind: ControlKind, value: &str) {
        self.interrupt_composition(field);
        let value = if kind == ControlKind::Textarea {
            normalize_lines(value)
        } else {
            sanitize_text(value)
        };
        let differs = self.value(field).as_deref() != Some(value.as_str());
        if let Some(control) = self.control_mut(field) {
            control.editor.history.clear();
            // As in HTML, a new value puts the caret at its end.
            if differs {
                control.editor.collapse(value.len());
            }
        }
        self.set_dirty_value(field, value);
    }

    /// Makes `value` the dirty value of the text field `node`, as an edit by
    /// the user does.
    pub(crate) fn set_edited_value(&mut self, node: NodeId, value: String) {
        self.set_dirty_value(node, value);
    }

    /// Makes `value` the dirty value of a text field or range.
    pub(super) fn set_dirty_value(&mut self, node: NodeId, value: String) {
        let Some(control) = self.control_mut(node) else {
            return;
        };
        if control.value.as_ref() != Some(&value) {
            control.value = Some(value);
            self.control_changed(node);
        }
    }
}
