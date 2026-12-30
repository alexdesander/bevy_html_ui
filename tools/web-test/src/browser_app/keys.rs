//! The keys that the checks press.

/// A key as `Input.dispatchKeyEvent` names it.
#[derive(Clone, Copy)]
pub struct Key<'a> {
    pub key: &'a str,
    /// The place on the keyboard, whatever the layout.
    pub code: &'a str,
    /// The virtual key code of Windows.
    pub virtual_key: u32,
}

const fn key(key: &'static str, code: &'static str, virtual_key: u32) -> Key<'static> {
    Key {
        key,
        code,
        virtual_key,
    }
}

pub const A: Key = key("a", "KeyA", 65);
pub const B: Key = key("b", "KeyB", 66);
pub const C: Key = key("c", "KeyC", 67);
pub const V: Key = key("v", "KeyV", 86);
pub const X: Key = key("x", "KeyX", 88);
pub const Y: Key = key("y", "KeyY", 89);
pub const Z: Key = key("z", "KeyZ", 90);
pub const UPPER_A: Key = key("A", "KeyA", 65);
pub const UPPER_Z: Key = key("Z", "KeyZ", 90);
/// `@` as AltGr+Q types it on a German keyboard.
pub const AT: Key = key("@", "KeyQ", 81);

pub const CYRILLIC_A: Key = key("ф", "KeyA", 65);
pub const CYRILLIC_C: Key = key("с", "KeyC", 67);
pub const CYRILLIC_V: Key = key("м", "KeyV", 86);
pub const CYRILLIC_Z: Key = key("я", "KeyZ", 90);

pub const BACKSPACE: Key = key("Backspace", "Backspace", 8);
pub const TAB: Key = key("Tab", "Tab", 9);
pub const ENTER: Key = key("Enter", "Enter", 13);
pub const CONTROL: Key = key("Control", "ControlLeft", 17);
pub const END: Key = key("End", "End", 35);
pub const HOME: Key = key("Home", "Home", 36);
pub const LEFT: Key = key("ArrowLeft", "ArrowLeft", 37);
pub const RIGHT: Key = key("ArrowRight", "ArrowRight", 39);
pub const INSERT: Key = key("Insert", "Insert", 45);
pub const DELETE: Key = key("Delete", "Delete", 46);
pub const F2: Key = key("F2", "F2", 113);
pub const F8: Key = key("F8", "F8", 119);
pub const F9: Key = key("F9", "F9", 120);

/// The modifiers that are held, as bits of the protocol's `modifiers`.
pub const NONE: u32 = 0;
pub const ALT: u32 = 1;
pub const CTRL: u32 = 2;
pub const SHIFT: u32 = 8;
