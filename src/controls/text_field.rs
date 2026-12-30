//! The editing state of the text fields of a document: their selection and
//! the composition of an input method.

use super::editor::{Editor, utf16_len};
use crate::{Dom, NodeId};

impl Dom {
    /// The selection of a text field, as HTML's `selectionStart` and
    /// `selectionEnd` give it: in UTF-16 code units, the start first. Both
    /// are the caret where nothing is selected. `None` for anything but a
    /// text field.
    pub fn selection_range(&self, node: NodeId) -> Option<(usize, usize)> {
        let editor = self.editor(node)?;
        let value = self.value(node)?;
        let (start, end) = editor.clamped(&value).selection();
        Some((utf16_len(&value[..start]), utf16_len(&value[..end])))
    }

    /// The editing state of the text field `node`.
    pub(crate) fn editor(&self, node: NodeId) -> Option<&Editor> {
        self.control(node)
            .filter(|control| control.kind.is_text())
            .map(|control| &control.editor)
    }

    /// As [`editor`](Self::editor), to change it.
    pub(crate) fn editor_mut(&mut self, node: NodeId) -> Option<&mut Editor> {
        self.control_mut(node)
            .filter(|control| control.kind.is_text())
            .map(|control| &mut control.editor)
    }

    /// Ends the composition of `node`, if one is open. Its text stays in the
    /// value, with the caret after it.
    ///
    /// Returns whether an undo step was dropped, as
    /// [`History::record`](super::editor::History::record) does.
    pub(crate) fn interrupt_composition(&mut self, node: NodeId) -> bool {
        let Some(control) = self.control_mut(node) else {
            return false;
        };
        let Some((_, end)) = control.editor.composition else {
            return false;
        };
        // The input method may have selected a clause. That is no selection
        // of the user's, so it goes.
        control.editor.collapse(end);
        let value = control.value.as_deref().unwrap_or_default();
        let dropped = control.editor.finish_composition(value, false);
        self.reset_ime();
        dropped
    }

    /// Makes everything stale that the input method still sends for the
    /// input so far. The plugin then starts a new input.
    pub(crate) fn reset_ime(&mut self) {
        self.ime_generation = self.ime_generation.wrapping_add(1);
    }
}

/// `value` with every line break as a line feed, as a textarea keeps it.
pub(super) fn normalize_lines(value: &str) -> String {
    if !value.contains('\r') {
        return value.to_owned();
    }
    value.replace("\r\n", "\n").replace('\r', "\n")
}

/// `value` without line breaks, as a single-line input keeps it.
pub(super) fn sanitize_text(value: &str) -> String {
    value
        .chars()
        .filter(|&char| char != '\n' && char != '\r')
        .collect()
}
