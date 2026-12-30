//! What the events of the page do.

use super::fields::Fields;
use crate::{
    controls::editor::Editor,
    plugin::input::{Step, TextMessage},
};
use wasm_bindgen::prelude::*;
use web_sys::{
    ClipboardEvent, CompositionEvent, DataTransfer, Event, EventTarget, FocusEvent, InputEvent,
    KeyboardEvent, PointerEvent,
};

impl Fields {
    /// Handles an event of the document, the canvas or a hidden field.
    pub(super) fn event(&self, event: Event) {
        let Some(target) = event.target() else { return };
        if !self.canvas.is_connected() {
            return;
        }
        let kind = event.type_();
        match kind.as_str() {
            "focus" | "blur" => self.focus_event(&event, &kind, &target),
            "pointerdown" if target == *self.canvas.as_ref() => self.pointer_down(&event),
            "pointerdown" => {}
            "pointerup" | "pointercancel" => self.pointer_up(&event, &kind),
            "touchend" => {
                // iOS Safari shows the keyboard only for a focus in the `touchend`
                // event itself. The next frame would be too late.
                if let Some(tap) = self.lifted.take() {
                    self.focus(tap.password, tap.mode);
                }
            }
            _ if self.owns(&target) => {
                self.field_event(&event, &kind, target == *self.password.as_ref());
            }
            _ => {}
        }
    }

    /// Hides from the page and winit that focus moves between the canvas and the
    /// hidden fields. If a hidden field gets focus from elsewhere or loses it to
    /// elsewhere, the canvas gets the same event.
    fn focus_event(&self, event: &Event, kind: &str, target: &EventTarget) {
        let is_field = self.owns(target);
        if !is_field && *target != *self.canvas.as_ref() {
            return;
        }
        let Some(focus) = event.dyn_ref::<FocusEvent>() else {
            return;
        };
        let stays_here = focus
            .related_target()
            .is_some_and(|other| self.owns(&other) || other == *self.canvas.as_ref());
        if stays_here {
            event.stop_immediate_propagation();
        } else if is_field && let Ok(copy) = FocusEvent::new(kind) {
            let _ = self.canvas.dispatch_event(&copy);
        }
    }

    /// Handles a press on the canvas: once on the way down from the document, before
    /// winit gets it, and once on the canvas.
    fn pointer_down(&self, event: &Event) {
        if event.event_phase() != Event::CAPTURING_PHASE {
            self.restore_tab_index();
            return;
        }
        if let Some(pointer) = event.dyn_ref::<PointerEvent>()
            && pointer.pointer_type() == "touch"
            && pointer.is_primary()
        {
            self.finger.set(Some(pointer.pointer_id() as u64));
        }
        if self.has_focus() {
            // winit gives focus to the canvas. Even if it came right back to the
            // hidden field, Chromium would commit a composition. Without a
            // `tabindex` the canvas cannot get focus.
            self.take_tab_index();
            event.prevent_default();
        }
    }

    fn pointer_up(&self, event: &Event, kind: &str) {
        if let Some(pointer) = event.dyn_ref::<PointerEvent>()
            && self.finger.get() == Some(pointer.pointer_id() as u64)
        {
            self.finger.set(None);
            let tap = self.tap.take();
            self.lifted.set(tap.filter(|_| kind == "pointerup"));
        }
    }

    /// Handles an event of a hidden field, and wakes the app if it did something.
    fn field_event(&self, event: &Event, kind: &str, password: bool) {
        if let Some(key) = event.dyn_ref::<KeyboardEvent>() {
            // winit wakes the app, because it gets a copy.
            self.key(key);
            return;
        }
        match kind {
            "beforeinput" => {
                if let Some(input) = event.dyn_ref::<InputEvent>() {
                    self.before_input(input, password);
                }
            }
            "compositionend" if self.composing.replace(false) => {
                let data = event
                    .dyn_ref::<CompositionEvent>()
                    .and_then(|composition| composition.data());
                self.composition_end(data.unwrap_or_default(), password);
            }
            // The event is queued. It can arrive after the other field took over.
            "selectionchange" if !self.composing.get() && self.field(password).is_connected() => {
                self.send_selection(password);
            }
            "copy" | "cut" | "paste" => {
                event.prevent_default();
                if let Some(data) = event
                    .dyn_ref::<ClipboardEvent>()
                    .and_then(|clipboard| clipboard.clipboard_data())
                {
                    self.clipboard(kind, password, data);
                }
            }
            _ => return,
        }
        self.wake();
    }

    /// Commits the text of a composition.
    fn composition_end(&self, text: String, password: bool) {
        self.note_selection(password);
        if password {
            // On macOS a dead key composes in a password field too.
            self.push(TextMessage::Text(text.into()));
            return;
        }
        // Chromium sends the final text in the last update too. Both are one edit.
        let mut pending = self.pending.borrow_mut();
        if let Some(Step::Text(TextMessage::Preedit { text: last, .. })) = pending.last()
            && last.as_str() == text
        {
            pending.pop();
        }
        pending.push(Step::Text(TextMessage::Commit(text.into())));
    }

    /// Pastes from `data`, or copies the selection to it. A password cannot be
    /// copied.
    fn clipboard(&self, kind: &str, password: bool, data: DataTransfer) {
        if kind == "paste" {
            if let Ok(text) = data.get_data("text/plain")
                && !text.is_empty()
            {
                self.send_selection(password);
                self.push(TextMessage::Paste(text));
            }
            return;
        }
        if password {
            return;
        }
        let Some((start, end)) = self.selection(false).filter(|(start, end)| start < end) else {
            return;
        };
        let value = self.text.value();
        // The editor turns the UTF-16 units into bytes.
        let mut range = Editor::default();
        range.select_range(&value, start, end);
        let selected = &value[range.anchor..range.caret];
        if data.set_data("text/plain", selected).is_ok() && kind == "cut" {
            self.send_selection(false);
            self.push(TextMessage::Cut);
        }
    }
}
