//! The keys that the steps of an `.input` file name.

use std::fmt;

/// A key with its modifiers, such as `Shift+Tab` or `Ctrl+Shift+ArrowLeft`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub name: KeyName,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyName {
    Tab,
    Enter,
    Space,
    Escape,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    PageUp,
    PageDown,
    Home,
    End,
    Backspace,
    Delete,
    Insert,
    /// A printable ASCII character other than the space, as typed.
    Char(char),
}

/// The key that types `char`, without modifiers.
pub fn typed_key(char: char) -> Key {
    Key {
        ctrl: false,
        alt: false,
        shift: false,
        name: match char {
            ' ' => KeyName::Space,
            char => KeyName::Char(char),
        },
    }
}

impl Key {
    /// The modifiers in the order in which they are written.
    const MODIFIERS: [&str; 3] = ["Ctrl+", "Alt+", "Shift+"];

    /// Reads a key. The modifiers may be in any order, each at most once.
    pub(super) fn parse(text: &str) -> Option<Key> {
        let mut held = [false; 3];
        let mut name = text;
        // A modifier that ends the text is not one: `Ctrl++` is the plus key.
        while let Some(index) = Key::MODIFIERS
            .iter()
            .position(|modifier| name.len() > modifier.len() && name.starts_with(modifier))
        {
            if std::mem::replace(&mut held[index], true) {
                return None;
            }
            name = &name[Key::MODIFIERS[index].len()..];
        }
        let [ctrl, alt, shift] = held;
        Some(Key {
            ctrl,
            alt,
            shift,
            name: KeyName::parse(name)?,
        })
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, modifier) in [self.ctrl, self.alt, self.shift]
            .into_iter()
            .zip(Key::MODIFIERS)
        {
            if held {
                f.write_str(modifier)?;
            }
        }
        f.write_str(&self.name.name())
    }
}

impl KeyName {
    /// All but the characters.
    const NAMED: [KeyName; 15] = [
        KeyName::Tab,
        KeyName::Enter,
        KeyName::Space,
        KeyName::Escape,
        KeyName::ArrowUp,
        KeyName::ArrowDown,
        KeyName::ArrowLeft,
        KeyName::ArrowRight,
        KeyName::PageUp,
        KeyName::PageDown,
        KeyName::Home,
        KeyName::End,
        KeyName::Backspace,
        KeyName::Delete,
        KeyName::Insert,
    ];

    /// The name in an `.input` file. For all but the characters, it is also
    /// the DOM's `code`.
    pub fn name(self) -> String {
        match self {
            KeyName::Char(char) => char.to_string(),
            named => format!("{named:?}"),
        }
    }

    fn parse(text: &str) -> Option<KeyName> {
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(char), None) if char.is_ascii_graphic() => Some(KeyName::Char(char)),
            _ => KeyName::NAMED.into_iter().find(|key| key.name() == text),
        }
    }
}
