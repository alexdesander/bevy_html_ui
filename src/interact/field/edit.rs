//! Edits of a text field by the user: their limits, their undo steps and the
//! `input` event.

use smol_str::SmolStr;

use crate::{
    Document, Location, NodeId,
    controls::editor::{Edit, Edited, Group},
    interact::{Context, EventInfo, EventKind, EventSource, Interaction},
    limits::{MAX_FIELD_VALUE, MAX_UNDO_STEPS},
};

impl Document {
    /// Types `text` into the focused text field, if there is one. While an
    /// input method composes, typed text is ignored.
    pub(in crate::interact) fn type_text(
        &mut self,
        state: &mut Interaction,
        text: &str,
        context: &Context,
    ) {
        if let Some(node) = self.editable_field(state)
            && !self.composing(node)
        {
            self.edit_field(state, node, Edit::Insert(text), Group::Typing, context);
        }
    }

    /// Applies `edit` to the focused text field `node`, unless it is
    /// `readonly`. The edit joins the undo history as `group` says.
    pub(super) fn edit_field(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        edit: Edit,
        group: Group,
        context: &Context,
    ) {
        if self.readonly(node) {
            return;
        }
        // Recorded from Chromium: an edit that changes nothing, as at
        // `maxlength`, still scrolls to the caret. Text that is only a control
        // character, such as that of Enter, is no edit.
        self.caret_stale |=
            !matches!(edit, Edit::Insert(text) if text.chars().all(char::is_control));
        let dom = self.dom();
        let value = dom.value(node).unwrap_or_default();
        let Some(mut editor) = dom.editor(node).map(|editor| editor.clamped(&value)) else {
            return;
        };
        let selection = editor.directed_selection();
        let edited = editor.edit(&value, edit, self.max_length(node), self.password(node));
        let cut = matches!(edited, Edited::Cut(_));
        let Some(new) = state.edited_value(edited) else {
            return;
        };
        if cut && new == value {
            return;
        }
        let data = match edit {
            Edit::Back(_) | Edit::Forward(_) => None,
            // As in the DOM, Enter has no data, but a pasted line break has.
            Edit::Multiline("\n") if group == Group::Typing => None,
            Edit::Insert(_) | Edit::Multiline(_) => {
                let start = selection.caret.min(selection.anchor);
                Some(SmolStr::from(&new[start..editor.caret]))
            }
        };
        let Some(slot) = self.dom_mut().editor_mut(node) else {
            return;
        };
        (slot.caret, slot.anchor, slot.affinity) = (editor.caret, editor.anchor, editor.affinity);
        let dropped = slot.history.record(
            &value,
            &new,
            selection,
            editor.directed_selection(),
            group,
            state.now,
        );
        state.report_undo_limit(dropped);
        let info = edit_info(state, data);
        self.set_field_value(state, node, new, info, context);
    }

    /// The edit that inserts `text` into the text field `node`.
    pub(super) fn insertion<'a>(&self, node: NodeId, text: &'a str) -> Edit<'a> {
        if self.multiline(node) {
            Edit::Multiline(text)
        } else {
            Edit::Insert(text)
        }
    }

    /// Makes `new` the value of the text field `node` as an edit of the user,
    /// and sends `input` with `info`.
    pub(super) fn set_field_value(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        new: String,
        info: EventInfo,
        context: &Context,
    ) {
        if let Some(editor) = self.dom_mut().editor_mut(node) {
            editor.goal_x = None;
        }
        self.dom_mut().set_edited_value(node, new);
        self.caret_moved(state, node);
        self.dispatch(state, EventKind::Input, node, info, context);
    }
}

/// The information of an event about the text `data`.
pub(super) fn edit_info(state: &Interaction, data: Option<SmolStr>) -> EventInfo {
    EventInfo {
        data,
        ..EventInfo::without_pointer(state, EventSource::Keyboard)
    }
}

impl Interaction {
    /// The value after an edit, if it made one. Reports the first edit in a row
    /// that was cut at the limit of a value.
    pub(super) fn edited_value(&mut self, edited: Edited) -> Option<String> {
        let cut = matches!(edited, Edited::Cut(_));
        if cut && !self.field.cut_reported {
            let message = format!(
                "typed text would make a text field's value longer than {MAX_FIELD_VALUE} bytes: the rest is left out"
            );
            self.report(Location::START, &message);
        }
        self.field.cut_reported = cut;
        match edited {
            Edited::Nothing => None,
            Edited::Cut(new) | Edited::Changed(new) => Some(new),
        }
    }

    /// Reports that recording an edit `dropped` an undo step.
    pub(super) fn report_undo_limit(&mut self, dropped: bool) {
        if dropped {
            let message = format!(
                "a text field's undo history would hold more than {MAX_UNDO_STEPS} steps: the oldest are left out"
            );
            self.report(Location::START, &message);
        }
    }
}
