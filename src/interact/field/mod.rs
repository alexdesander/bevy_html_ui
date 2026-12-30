//! Text fields under input: typing, the editing keys, the pointer, the
//! clipboard and the input method.
//!
//! What an edit does to a value is in
//! [`controls::editor`](crate::controls::editor). This module decides which
//! edit an input makes, and sends the events.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `edit` | applying an edit, with undo and `input` |
//! | `keys` | the editing keys and the moves of the caret |
//! | `commands` | select all, the clipboard, undo and redo |
//! | `pointer` | placing the caret and selecting with the pointer |
//! | `composition` | the text of an input method |
//! | `ime` | what the owner tells the input method of the system |
//!
//! A text field sends `input` at each edit. It sends `change` when its value is
//! committed and differs from the one at focus or at the last commit. Losing
//! focus commits, before `blur`, and so does Enter in a single line.

mod commands;
mod composition;
mod edit;
mod ime;
mod keys;
mod pointer;

use std::time::Duration;

pub use ime::{ImeField, InputMode};
use pointer::FieldPress;

use super::{EventKind, Interaction, ScrollBehavior};
use crate::{ControlKind, Document, ElementState, NodeId, layout::BoxId};

/// How long the caret shows, and then hides, while it blinks. This is
/// Chromium's default.
pub(crate) const CARET_BLINK: Duration = Duration::from_millis(500);

/// The character that a password field shows for each of its characters.
const PASSWORD_MASK: char = '\u{2022}';

/// The input to text fields that is under way.
#[derive(Default)]
pub(super) struct FieldInput {
    /// The press of the primary button in a text field, until its release.
    pub(super) press: Option<FieldPress>,
    /// Whether the last edit was cut at the limit of a value. This is reported
    /// once, until an edit fits again.
    cut_reported: bool,
}

/// Which text field takes input, and of what kind it is.
impl Document {
    /// The focused text field if it shows a caret: it is in the document and
    /// not disabled.
    pub(crate) fn caret_field(&self) -> Option<NodeId> {
        self.editable_field(self.interaction())
    }

    /// The focused text field, if it takes text and keys.
    fn editable_field(&self, state: &Interaction) -> Option<NodeId> {
        state.focus.node.filter(|&node| self.editable(state, node))
    }

    /// Whether `node` is the focused text field and not disabled.
    fn editable(&self, state: &Interaction, node: NodeId) -> bool {
        state.focus.node == Some(node)
            && self.dom().contains(node)
            && self.dom().editor(node).is_some()
            && !self.disabled(node)
    }

    /// Whether `node` is a `textarea`.
    pub(crate) fn multiline(&self, node: NodeId) -> bool {
        self.dom().control_kind(node) == Some(ControlKind::Textarea)
    }

    fn password(&self, node: NodeId) -> bool {
        self.dom().control_kind(node) == Some(ControlKind::Password)
    }

    fn readonly(&self, node: NodeId) -> bool {
        self.dom().attribute(node, "readonly").is_some()
    }

    /// The `maxlength` of `node`, in UTF-16 code units.
    fn max_length(&self, node: NodeId) -> Option<usize> {
        self.dom()
            .attribute(node, "maxlength")
            .and_then(|text| text.trim().parse().ok())
    }

    /// Whether `node` is a text field with an open composition.
    pub(super) fn composing(&self, node: NodeId) -> bool {
        self.dom()
            .editor(node)
            .is_some_and(|editor| editor.composition.is_some())
    }

    fn shows_placeholder(&self, node: NodeId) -> bool {
        self.dom()
            .state(node)
            .contains(ElementState::PLACEHOLDER_SHOWN)
    }
}

/// From the value of a text field to the text that is laid out.
impl Document {
    /// The box that holds the lines of the text field `node`.
    pub(crate) fn field_root(&self, node: NodeId) -> Option<BoxId> {
        let field = self.boxes.get(self.boxes.box_of(node)?);
        field
            .children
            .iter()
            .copied()
            .find(|&child| self.boxes.get(child).inline.is_some())
    }

    /// The byte offset into the shown text for the byte offset `at` into
    /// `value`. They differ in a password field, which shows a mask.
    pub(crate) fn shown_index(&self, node: NodeId, value: &str, at: usize) -> usize {
        if self.password(node) {
            value[..at.min(value.len())].chars().count() * PASSWORD_MASK.len_utf8()
        } else {
            at
        }
    }

    /// The byte offset into `value` for the byte offset `shown` into the shown
    /// text.
    fn value_index(&self, node: NodeId, value: &str, shown: usize) -> usize {
        if self.password(node) {
            let characters = shown / PASSWORD_MASK.len_utf8();
            value
                .char_indices()
                .nth(characters)
                .map_or(value.len(), |(index, _)| index)
        } else if self.shows_placeholder(node) {
            0
        } else {
            value.floor_char_boundary(shown)
        }
    }
}

/// Focus, the caret and the selection.
impl Document {
    /// Begins the editing of `node`, which got focus.
    pub(super) fn field_focused(&mut self, state: &Interaction, node: NodeId) {
        let Some(value) = self.dom().value(node) else {
            return;
        };
        let Some(editor) = self.dom_mut().editor_mut(node) else {
            return;
        };
        editor.goal_x = None;
        editor.history.close();
        editor.clamp(&value);
        editor.committed = Some(value);
        self.caret_moved(state, node);
    }

    /// [`field_focused`](Self::field_focused) after a key or a navigation
    /// action, which also selects the whole value of a single-line field.
    pub(super) fn field_reached_by_navigation(&mut self, state: &Interaction, node: NodeId) {
        self.field_focused(state, node);
        if self.multiline(node) {
            return;
        }
        if let Some(editor) = self.dom_mut().editor_mut(node) {
            editor.anchor = 0;
            editor.caret = editor.committed.as_ref().map_or(0, String::len);
        }
    }

    /// Ends the editing of `node`, which lost focus. A single line scrolls back
    /// to its start.
    pub(super) fn field_blurred(&mut self, node: NodeId) {
        if let Some(editor) = self.dom_mut().editor_mut(node) {
            editor.committed = None;
            editor.history.close();
        }
        if !self.multiline(node) {
            self.scroll_to_with(node, 0.0, 0.0, ScrollBehavior::Instant);
        }
        self.caret_stale = true;
    }

    /// Commits the value of the text field `node`. Returns the `change` event
    /// to send, if the value differs from the one at focus or the last commit.
    pub(super) fn commit_field(&mut self, node: NodeId) -> Option<EventKind> {
        let value = self.dom().value(node)?;
        let editor = self.dom_mut().editor_mut(node)?;
        if editor.committed.as_ref()? == &value {
            return None;
        }
        editor.committed = Some(value);
        Some(EventKind::Change)
    }

    /// Starts the blink of the caret anew.
    pub(super) fn restart_blink(&mut self, state: &Interaction, node: NodeId) {
        if let Some(editor) = self.dom_mut().editor_mut(node) {
            editor.moved_at = state.now;
        }
    }

    /// Notes that the caret moved or that the value changed. The next update
    /// scrolls to the caret and paints it again.
    fn caret_moved(&mut self, state: &Interaction, node: NodeId) {
        self.restart_blink(state, node);
        self.caret_stale = true;
    }

    /// Sets the selection of the text field `node`, in UTF-16 code units, as
    /// `setSelectionRange(start, end)` does in a script.
    ///
    /// An end past the value counts as the end of the value, and a start past
    /// the end as the end. Returns false, and changes nothing, if `node` is no
    /// text field.
    pub fn set_selection_range(&mut self, node: NodeId, start: usize, end: usize) -> bool {
        self.dom_mut().interrupt_composition(node);
        let Some(value) = self.dom().value(node) else {
            return false;
        };
        let now = self.interaction().now;
        let Some(editor) = self.dom_mut().editor_mut(node) else {
            return false;
        };
        editor.select_range(&value, start, end);
        editor.moved_at = now;
        true
    }
}
