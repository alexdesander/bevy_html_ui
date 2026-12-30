//! Handing what an input method or the browser wrote to the document.

use super::TextMessage;
use crate::{
    Clipboard, Document, Formatters, ImeField, Input, Key, KeyInput, MemoryClipboard, Modifiers,
    Sources,
};
use bevy::window::Ime;
use bevy_ecs::prelude::*;

/// The message for an event of the window's input method, and the window.
pub(in crate::plugin::input) fn native(ime: &Ime) -> Option<(Entity, TextMessage)> {
    Some(match ime {
        Ime::Preedit {
            window,
            value,
            cursor,
        } => (
            *window,
            TextMessage::Preedit {
                text: value.as_str().into(),
                cursor: *cursor,
            },
        ),
        Ime::Commit { window, value } => (*window, TextMessage::Commit(value.as_str().into())),
        Ime::Disabled { window } => (*window, TextMessage::Disabled),
        Ime::Enabled { .. } => return None,
    })
}

/// Hands `message`, which was meant for the field `owner`, to the document.
///
/// It is dropped if another field has focus. Typed and pasted text is not: it goes
/// where focus is, as a key does that follows a Tab in the same frame.
pub(in crate::plugin::input) fn deliver(
    document: &mut Document,
    owner: ImeField,
    message: TextMessage,
    sources: &dyn Sources,
    formatters: &Formatters,
    clipboard: &mut dyn Clipboard,
) {
    let Some(field) = document.ime_field() else {
        return;
    };
    let follows_focus = matches!(message, TextMessage::Text(_) | TextMessage::Paste(_));
    if !follows_focus && (field.node != owner.node || field.generation != owner.generation) {
        return;
    }
    let input = match message {
        TextMessage::SetSelection(start, end) => {
            document.set_selection_range(field.node, start, end);
            return;
        }
        TextMessage::Paste(text) => {
            let clipboard = &mut MemoryClipboard { text: Some(text) };
            document.handle(control_key("v", "KeyV"), sources, formatters, clipboard);
            return;
        }
        // The browser has the text on its clipboard. Only the edit is left.
        #[cfg(target_arch = "wasm32")]
        TextMessage::Cut => {
            let clipboard = &mut MemoryClipboard::default();
            document.handle(control_key("x", "KeyX"), sources, formatters, clipboard);
            return;
        }
        TextMessage::Text(text) => Input::Text(text),
        TextMessage::DeleteSurrounding { before, after } => {
            Input::DeleteSurrounding { before, after }
        }
        // The rest is about compositions, which such a field does not take.
        _ if !field.ime => return,
        TextMessage::Preedit { text, cursor } => Input::Preedit { text, cursor },
        TextMessage::Commit(text) => Input::Commit(text),
        TextMessage::Disabled => Input::ImeDisabled,
    };
    document.handle(input, sources, formatters, clipboard);
}

/// The press of a key together with Control.
fn control_key(key: &str, code: &str) -> Input {
    Input::Key(KeyInput {
        key: Key::Character(key.into()),
        code: code.into(),
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            ctrl: true,
            ..Default::default()
        },
    })
}
