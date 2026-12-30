//! The composition of an input method: text in the value that is not committed.
//!
//! While a composition is open, the field takes every key and ignores typed
//! text. The input method replaces the text ([`Document::preedit`]) until it
//! commits or cancels it. The document can also end it, for example when focus
//! moves ([`Document::end_composition`]).
//!
//! | When | Events |
//! | --- | --- |
//! | the first text comes | `compositionstart` with the text it replaces |
//! | each text comes | `compositionupdate`, `input` |
//! | it is committed or canceled | `compositionupdate`, `input`, `compositionend` |
//!
//! A composition is one undo step.

use smol_str::SmolStr;

use super::edit::edit_info;
use crate::{
    Document, NodeId,
    controls::editor::{By, Edit, Edited, Group, inserted_text},
    interact::{Context, Event, EventInfo, EventKind, Interaction},
};

/// What a text of the input method does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ImeStep {
    /// It replaces the composition, which stays open. The cursor of the input
    /// method covers a range in it, in bytes.
    Update { cursor: Option<(usize, usize)> },
    /// It replaces the composition and stays in the value.
    Commit,
    /// The composition is removed.
    Cancel,
}

impl Document {
    /// The text field that takes text from the input method.
    fn ime_target(&self, state: &Interaction) -> Option<NodeId> {
        self.editable_field(state)
            .filter(|&node| !self.readonly(node) && !self.password(node))
    }

    /// Makes `text` the composition, or cancels it if the text is empty.
    pub(in crate::interact) fn preedit(
        &mut self,
        state: &mut Interaction,
        text: SmolStr,
        cursor: Option<(usize, usize)>,
        context: &Context,
    ) {
        let Some(node) = self.ime_target(state) else {
            return;
        };
        if !self.inserts_nothing(node, &text) {
            self.compose(state, node, text, ImeStep::Update { cursor }, context);
        } else if self.composing(node) {
            self.compose(state, node, text, ImeStep::Cancel, context);
        }
    }

    /// Commits `text` in place of the composition. Without an open one, it is
    /// typed.
    pub(in crate::interact) fn commit_composition(
        &mut self,
        state: &mut Interaction,
        text: SmolStr,
        context: &Context,
    ) {
        let Some(node) = self.ime_target(state) else {
            return;
        };
        if !self.composing(node) {
            let edit = self.insertion(node, &text);
            self.edit_field(state, node, edit, Group::Typing, context);
        } else if self.inserts_nothing(node, &text) {
            self.compose(state, node, text, ImeStep::Cancel, context);
        } else {
            self.compose(state, node, text, ImeStep::Commit, context);
        }
    }

    /// Whether `text` is empty or has only characters that `node` does not
    /// take.
    fn inserts_nothing(&self, node: NodeId, text: &str) -> bool {
        let multiline = self.multiline(node);
        text.chars()
            .all(|char| char.is_control() && !(multiline && matches!(char, '\r' | '\n')))
    }

    /// Does one step of a composition in `node`, and opens one if none is open.
    fn compose(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        text: SmolStr,
        step: ImeStep,
        context: &Context,
    ) {
        let value = self.dom().value(node).unwrap_or_default();
        let Some(editor) = self.dom().editor(node) else {
            return;
        };
        let starting = editor.composition.is_none();
        let mut edit = editor.clamped(&value);
        let (start, end) = editor.composition.unwrap_or_else(|| edit.selection());
        (edit.anchor, edit.caret) = (start, end);
        let edited = match step {
            ImeStep::Cancel => edit.edit(&value, Edit::Back(By::Grapheme), None, false),
            // As in Chromium, only a commit keeps to `maxlength`.
            ImeStep::Commit => {
                let limit = self.max_length(node);
                edit.edit(&value, self.insertion(node, &text), limit, false)
            }
            ImeStep::Update { .. } => edit.edit(&value, self.insertion(node, &text), None, false),
        };
        let Some(new) = state.edited_value(edited) else {
            return;
        };
        let inserted = &new[start..edit.caret];
        // The limit of a value can cut the whole text.
        if inserted.is_empty() && matches!(step, ImeStep::Update { .. }) {
            return;
        }
        let data = (step != ImeStep::Cancel).then(|| SmolStr::from(inserted));
        if starting {
            let info = edit_info(state, Some(SmolStr::from(&value[start..end])));
            self.dispatch(state, EventKind::CompositionStart, node, info, context);
        }
        let info = edit_info(state, Some(text.clone()));
        self.dispatch(state, EventKind::CompositionUpdate, node, info, context);

        let multiline = self.multiline(node);
        let Some(editor) = self.dom_mut().editor_mut(node) else {
            return;
        };
        if starting {
            editor.begin_composition(value);
        }
        if let ImeStep::Update { cursor } = step {
            let offset = |at| kept_offset(&text, inserted, at, multiline);
            let cursor = cursor.map(|(from, to)| (offset(from), offset(to)));
            editor.preedit(start, inserted, cursor);
        } else {
            editor.collapse(edit.caret);
            let dropped = editor.finish_composition(&new, step == ImeStep::Cancel);
            state.report_undo_limit(dropped);
        }
        let info = EventInfo {
            composing: true,
            ..edit_info(state, data)
        };
        self.set_field_value(state, node, new, info, context);
        if !matches!(step, ImeStep::Update { .. }) {
            let info = edit_info(state, Some(text));
            self.dispatch(state, EventKind::CompositionEnd, node, info, context);
        }
    }

    /// Ends the open composition of the focused text field, if there is one.
    /// Its text stays in the value.
    ///
    /// The events are dispatched with `context`, or kept for the next dispatch
    /// without one. Recorded from Chromium: text past `maxlength` is cut first,
    /// with a `compositionupdate` and an `input` of its own.
    pub(in crate::interact) fn end_composition(
        &mut self,
        state: &mut Interaction,
        context: Option<&Context>,
    ) {
        let Some(node) = state.focus.node else { return };
        let Some(editor) = self.dom().editor(node) else {
            return;
        };
        let Some((start, end)) = editor.composition else {
            return;
        };
        let value = self.dom().value(node).unwrap_or_default();
        let text = SmolStr::from(&value[start..end]);
        let mut events = Vec::new();
        if let Some(kept) = self.cut_composition(node, &value, &text) {
            events.push((EventKind::CompositionUpdate, text.clone()));
            events.push((EventKind::Input, kept));
        }
        events.push((EventKind::CompositionEnd, text));
        state.report_undo_limit(self.dom_mut().interrupt_composition(node));
        if !state.window_blurred {
            self.caret_moved(state, node);
        }
        for (kind, data) in events {
            let info = EventInfo {
                composing: kind == EventKind::Input,
                ..edit_info(state, Some(data))
            };
            if let Some(context) = context {
                self.dispatch(state, kind, node, info, context);
            } else {
                state.output.push_pending(Event {
                    kind,
                    target: node,
                    info,
                });
            }
        }
    }

    /// Cuts the composition `text` of `node` to `maxlength`. Returns what is
    /// left of it, if this changed `value`.
    fn cut_composition(&mut self, node: NodeId, value: &str, text: &str) -> Option<SmolStr> {
        let editor = self.dom().editor(node)?;
        let (start, end) = editor.composition?;
        let mut edit = editor.clamped(value);
        (edit.anchor, edit.caret) = (start, end);
        let limit = self.max_length(node);
        let edited = edit.edit(value, self.insertion(node, text), limit, false);
        let Edited::Changed(new) = edited else {
            return None;
        };
        if new == value {
            return None;
        }
        let kept = SmolStr::from(&new[start..edit.caret]);
        if let Some(editor) = self.dom_mut().editor_mut(node) {
            editor.composition = Some((start, edit.caret));
        }
        self.dom_mut().set_edited_value(node, new);
        Some(kept)
    }

    /// Deletes `before` bytes before the composition or the selection, and
    /// `after` bytes after it, as the input method asked.
    pub(in crate::interact) fn delete_surrounding(
        &mut self,
        state: &mut Interaction,
        before: usize,
        after: usize,
        context: &Context,
    ) {
        let Some(node) = self.ime_target(state) else {
            return;
        };
        let value = self.dom().value(node).unwrap_or_default();
        let Some(editor) = self.dom_mut().editor_mut(node) else {
            return;
        };
        let selection = editor.directed_selection();
        let Some(new) = editor.delete_surrounding(&value, before, after) else {
            return;
        };
        let composing = editor.composition.is_some();
        // In a composition, the deletion is part of its undo step.
        if !composing {
            let dropped = editor.history.record(
                &value,
                &new,
                selection,
                editor.directed_selection(),
                Group::Alone,
                state.now,
            );
            state.report_undo_limit(dropped);
        }
        let info = EventInfo {
            composing,
            ..edit_info(state, None)
        };
        self.set_field_value(state, node, new, info, context);
    }
}

/// The offset into `inserted` for the offset `at` into `text`, which `inserted`
/// was made from. A field drops control characters.
fn kept_offset(text: &str, inserted: &str, at: usize, multiline: bool) -> usize {
    if inserted.len() == text.len() {
        return at;
    }
    inserted_text(&text[..text.floor_char_boundary(at)], multiline).len()
}
