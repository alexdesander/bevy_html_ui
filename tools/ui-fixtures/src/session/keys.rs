//! The key events of the Chrome DevTools Protocol.

use serde_json::{Value, json};

use crate::shared::{Key, KeyName};

/// What the protocol tells of a key, besides whether it is pressed.
struct KeyData {
    /// The DOM's `KeyboardEvent.key`.
    key: String,
    /// The DOM's `KeyboardEvent.code`.
    code: String,
    /// The virtual key code of Windows.
    virtual_key: u32,
    /// The text that the key types.
    text: String,
}

impl KeyData {
    fn of(name: KeyName) -> KeyData {
        let named = |virtual_key, text: &str| KeyData {
            key: name.name(),
            code: name.name(),
            virtual_key,
            text: text.to_owned(),
        };
        match name {
            KeyName::Backspace => named(8, ""),
            KeyName::Tab => named(9, ""),
            KeyName::Enter => named(13, "\r"),
            KeyName::Escape => named(27, ""),
            KeyName::Space => KeyData {
                key: " ".to_owned(),
                ..named(32, " ")
            },
            KeyName::PageUp => named(33, ""),
            KeyName::PageDown => named(34, ""),
            KeyName::End => named(35, ""),
            KeyName::Home => named(36, ""),
            KeyName::ArrowLeft => named(37, ""),
            KeyName::ArrowUp => named(38, ""),
            KeyName::ArrowRight => named(39, ""),
            KeyName::ArrowDown => named(40, ""),
            KeyName::Insert => named(45, ""),
            KeyName::Delete => named(46, ""),
            KeyName::Char(char) => KeyData::of_char(char),
        }
    }

    fn of_char(char: char) -> KeyData {
        let upper = char.to_ascii_uppercase();
        let (code, virtual_key) = if char.is_ascii_alphabetic() {
            (format!("Key{upper}"), u32::from(upper))
        } else if char.is_ascii_digit() {
            (format!("Digit{char}"), u32::from(char))
        } else {
            (String::new(), 0)
        };
        KeyData {
            key: char.to_string(),
            code,
            virtual_key,
            text: char.to_string(),
        }
    }
}

/// The parameters of `Input.dispatchKeyEvent` for `key` pressed or released.
pub fn key_event(key: Key, down: bool) -> Value {
    let mut data = KeyData::of(key.name);
    // With Ctrl held a key types nothing, as on a keyboard, and Chromium
    // takes the chord as a command (`Ctrl+A` selects all). With Alt alone a
    // Linux keyboard sends the key's text, and Chromium types it.
    if key.ctrl {
        data.text.clear();
    }
    let kind = match (down, data.text.is_empty()) {
        (false, _) => "keyUp",
        (true, true) => "rawKeyDown",
        (true, false) => "keyDown",
    };
    let mut event = json!({
        "type": kind, "key": data.key, "code": data.code,
        "windowsVirtualKeyCode": data.virtual_key, "nativeVirtualKeyCode": data.virtual_key,
        "modifiers": u8::from(key.alt) | u8::from(key.ctrl) << 1 | u8::from(key.shift) << 3,
    });
    if down && !data.text.is_empty() {
        event["text"] = data.text.as_str().into();
        event["unmodifiedText"] = data.text.into();
    }
    event
}
