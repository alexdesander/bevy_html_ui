//! Keys: the held modifiers, and the translation from Bevy's key messages.

use crate::{Handled, Input, Key, KeyInput, Modifiers, nav_for_key};
use bevy::input::{
    ButtonState,
    keyboard::{Key as LogicalKey, KeyCode, KeyboardInput},
};
use smol_str::SmolStr;

/// The modifier keys that are down. Bevy's key messages do not name them.
#[derive(Default)]
pub(super) struct ModifierKeys(Vec<KeyCode>);

impl ModifierKeys {
    /// Notes the press or release of a modifier. Returns the modifiers that are
    /// held after it.
    pub(super) fn update(&mut self, key: &KeyboardInput) -> Modifiers {
        use KeyCode::*;
        if matches!(
            key.key_code,
            ShiftLeft
                | ShiftRight
                | ControlLeft
                | ControlRight
                | AltLeft
                | AltRight
                | SuperLeft
                | SuperRight
        ) {
            self.0.retain(|&code| code != key.key_code);
            if key.state.is_pressed() {
                self.0.push(key.key_code);
            }
        }
        self.held()
    }

    /// The modifiers that are held.
    pub(super) fn held(&self) -> Modifiers {
        use KeyCode::*;
        let held = |a, b| self.0.contains(&a) || self.0.contains(&b);
        Modifiers {
            ctrl: held(ControlLeft, ControlRight),
            shift: held(ShiftLeft, ShiftRight),
            alt: held(AltLeft, AltRight),
            meta: held(SuperLeft, SuperRight),
        }
    }

    /// Forgets all keys. The window gets no releases while it has no focus.
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

/// The key of `message` for a document. `modifiers` are those held at that time.
pub(super) fn key_input(message: &KeyboardInput, modifiers: Modifiers) -> KeyInput {
    let key = match &message.logical_key {
        LogicalKey::Character(text) if text == " " => Key::Space,
        LogicalKey::Character(text) => Key::Character(text.as_str().into()),
        LogicalKey::Space => Key::Space,
        LogicalKey::Tab => Key::Tab,
        LogicalKey::Enter => Key::Enter,
        LogicalKey::Escape => Key::Escape,
        LogicalKey::ArrowUp => Key::ArrowUp,
        LogicalKey::ArrowDown => Key::ArrowDown,
        LogicalKey::ArrowLeft => Key::ArrowLeft,
        LogicalKey::ArrowRight => Key::ArrowRight,
        LogicalKey::PageUp => Key::PageUp,
        LogicalKey::PageDown => Key::PageDown,
        LogicalKey::Home => Key::Home,
        LogicalKey::End => Key::End,
        LogicalKey::Backspace => Key::Backspace,
        LogicalKey::Delete => Key::Delete,

        LogicalKey::Dead(_) => Key::Other(SmolStr::new_static("Dead")),
        LogicalKey::Unidentified(_) => Key::Other(SmolStr::new_static("Unidentified")),
        other => Key::Other(SmolStr::new(format!("{other:?}"))),
    };
    let code = match message.key_code {
        KeyCode::Unidentified(_) => SmolStr::new_static("Unidentified"),
        code => SmolStr::new(format!("{code:?}")),
    };
    KeyInput {
        key,
        code,
        pressed: message.state == ButtonState::Pressed,
        repeat: message.repeat,
        modifiers,
    }
}

/// Sends a key to a document, then the text that it types, then the navigation
/// action for it if `navigates` is set and the document has no use for the key.
pub(super) fn send_key(
    key: KeyInput,
    text: Option<&str>,
    navigates: bool,
    mut send: impl FnMut(Input) -> Handled,
) {
    let nav = if navigates { nav_for_key(&key) } else { None };
    // winit gives the text of a key without regard to Control. Control with Alt
    // can be AltGr, which types.
    let held = key.modifiers;
    let types = key.pressed && !held.meta && (!held.ctrl || held.alt);
    let handled = send(Input::Key(key));
    if types && let Some(text) = text {
        send(Input::Text(text.into()));
    }
    if !handled.key_used
        && let Some(nav) = nav
    {
        send(Input::Navigate(nav));
    }
}
