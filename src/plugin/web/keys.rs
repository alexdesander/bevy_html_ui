//! Keys of a hidden field, and the edits that the browser is about to make.

use super::fields::Fields;
use crate::{
    Key, KeyInput, Modifiers,
    plugin::input::{Step, TextMessage},
};
use bevy_winit::converters::convert_physical_key_code;
use wasm_bindgen::prelude::*;
use web_sys::{InputEvent, KeyboardEvent};
use winit::keyboard::PhysicalKey;

/// The `keyCode` of a key that an input method handles.
const COMPOSING_KEY_CODE: u32 = 229;

impl Fields {
    /// Sends a key to the document, and a copy of the event to the canvas, where
    /// winit and the page listen.
    ///
    /// What types text is left to the browser. It then sends `beforeinput`.
    pub(super) fn key(&self, event: &KeyboardEvent) {
        event.stop_propagation();
        let pressed = event.type_() == "keydown";
        let name = event.key();
        let code = event.code();
        // Control with Alt can be AltGr. On macOS, Meta is the key for shortcuts.
        let ctrl = (event.ctrl_key() || event.meta_key()) && !event.alt_key();
        let composing = self.composing.get() || event.key_code() == COMPOSING_KEY_CODE;
        if !composing && !uses_clipboard(&name, &code, ctrl, event.shift_key()) {
            let key = key_named(&name);
            let types = matches!(key, Key::Character(_) | Key::Space | Key::Other(_));
            if pressed && (ctrl || !types) {
                event.prevent_default();
            }
            self.pending.borrow_mut().push(Step::DomKey(KeyInput {
                key,
                code: code.as_str().into(),
                pressed,
                repeat: event.repeat(),
                modifiers: Modifiers {
                    ctrl,
                    shift: event.shift_key(),
                    alt: event.alt_key(),
                    meta: false,
                },
            }));
        }
        if let Ok(copy) =
            KeyboardEvent::new_with_keyboard_event_init_dict(&event.type_(), event.unchecked_ref())
        {
            let physical = PhysicalKey::from_key_code_attribute_value(&code);
            self.copies
                .borrow_mut()
                .push((convert_physical_key_code(physical), pressed));
            let _ = self.canvas.dispatch_event(&copy);
        }
    }

    /// Sends an edit to the document instead of letting the browser make it.
    ///
    /// The browser itself changes the field only during a composition, which
    /// cannot be prevented.
    pub(super) fn before_input(&self, event: &InputEvent, password: bool) {
        let kind = event.input_type();
        if self.composing.get() && kind != "insertCompositionText" {
            return;
        }
        // This has no effect on `insertCompositionText`.
        event.prevent_default();
        if !self.composing.get() {
            // An edit can replace a word that the browser selects just before this
            // event. Chromium does so, and Android keyboards reopen a word with
            // `compositionstart` and `compositionupdate` alone.
            self.send_selection(password);
        }
        let key = match kind.as_str() {
            "insertCompositionText" => {
                let text = event.data().unwrap_or_default();
                if self.composing.get() || !text.is_empty() {
                    self.composing.set(true);
                    if !password {
                        self.push(TextMessage::Preedit {
                            text: text.into(),
                            cursor: None,
                        });
                    }
                    return;
                }
                // The keyboard emptied a word that it had reopened. The word is
                // selected.
                Key::Backspace
            }
            "deleteContentBackward" | "deleteWordBackward" => Key::Backspace,
            "deleteContentForward" | "deleteWordForward" => Key::Delete,
            "insertLineBreak" | "insertParagraph" => Key::Enter,
            "historyUndo" => Key::Character("z".into()),
            "historyRedo" => Key::Character("y".into()),
            "insertText" | "insertReplacementText" => {
                if let Some(data) = event.data() {
                    self.push(TextMessage::Text(data.into()));
                }
                return;
            }
            _ => return,
        };
        self.pending.borrow_mut().push(Step::DomKey(KeyInput {
            key,
            code: Default::default(),
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                ctrl: kind.starts_with("deleteWord") || kind.starts_with("history"),
                ..Default::default()
            },
        }));
    }
}

/// Whether a key copies, cuts or pastes. The browser then sends an event for the
/// clipboard, which does the work.
fn uses_clipboard(name: &str, code: &str, ctrl: bool, shift: bool) -> bool {
    // On a layout with another script, the place of the key counts.
    let shortcut = if name.is_ascii() {
        name.to_ascii_lowercase()
    } else {
        code.trim_start_matches("Key").to_ascii_lowercase()
    };
    ctrl && matches!(shortcut.as_str(), "c" | "v" | "x" | "insert")
        || shift && matches!(name, "Insert" | "Delete")
}

/// The key for a value of `KeyboardEvent.key`.
fn key_named(name: &str) -> Key {
    match name {
        "Tab" => Key::Tab,
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "ArrowUp" => Key::ArrowUp,
        "ArrowDown" => Key::ArrowDown,
        "ArrowLeft" => Key::ArrowLeft,
        "ArrowRight" => Key::ArrowRight,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Home" => Key::Home,
        "End" => Key::End,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        " " => Key::Space,
        _ if name.chars().count() == 1 => Key::Character(name.into()),
        _ => Key::Other(name.into()),
    }
}
