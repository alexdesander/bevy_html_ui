//! What a document takes: [`Input`]s with their keys and buttons, and what
//! [`Document::handle`](crate::Document::handle) answers.

use smol_str::SmolStr;

use crate::css::Cursor;

/// An input to a document. Positions are in CSS px of its viewport.
#[derive(Clone, PartialEq, Debug)]
pub enum Input {
    /// The pointer moved to `(x, y)`.
    PointerMove {
        /// From the left.
        x: f32,
        /// From the top.
        y: f32,
    },
    /// A button was pressed at `(x, y)`.
    PointerDown {
        /// From the left.
        x: f32,
        /// From the top.
        y: f32,
        /// The button.
        button: Button,
        /// The presses in a row, from 1. The second press of a double click
        /// has 2.
        clicks: u8,
    },
    /// A button was released at `(x, y)`.
    PointerUp {
        /// From the left.
        x: f32,
        /// From the top.
        y: f32,
        /// The button.
        button: Button,
    },
    /// The pointer left the document.
    PointerLeave,
    /// The wheel turned at `(x, y)` by `(dx, dy)` CSS px. This scrolls, then
    /// dispatches `wheel`.
    Wheel {
        /// From the left.
        x: f32,
        /// From the top.
        y: f32,
        /// To the right.
        dx: f32,
        /// Down.
        dy: f32,
    },
    /// A key was pressed or released. This dispatches `keydown` or `keyup` at
    /// the focused element, or at the body.
    ///
    /// A focused control then takes the keys it uses. PageUp, PageDown, Home
    /// and End scroll if no control took them.
    Key(KeyInput),
    /// Text was typed, by a key press or its repeat. It goes into the focused
    /// text field without its control characters. With no text field focused,
    /// it does nothing.
    Text(SmolStr),
    /// The input method changed the text of its composition. Empty text
    /// cancels it.
    Preedit {
        /// The uncommitted text.
        text: SmolStr,
        /// The range of the cursor, as byte offsets into the text. `None`
        /// hides it.
        cursor: Option<(usize, usize)>,
    },
    /// The input method committed its composition. With none open, the text is
    /// typed.
    Commit(SmolStr),
    /// The input method deletes text around the composition or, with none open,
    /// around the selection.
    DeleteSurrounding {
        /// Bytes before its start.
        before: usize,
        /// Bytes after its end.
        after: usize,
    },
    /// The input method was turned off. This commits an open composition.
    ImeDisabled,
    /// A navigation action.
    Navigate(Nav),
    /// The window lost focus. This ends hover, a press and an activation, but
    /// the element keeps its focus.
    Blur,
    /// The window gained focus. The caret of the focused text field shows
    /// again and starts to blink anew.
    Focus,
}

impl Input {
    /// Where the pointer is, for an input that says it.
    pub(super) fn position(&self) -> Option<(f32, f32)> {
        match *self {
            Input::PointerMove { x, y }
            | Input::PointerDown { x, y, .. }
            | Input::PointerUp { x, y, .. }
            | Input::Wheel { x, y, .. } => Some((x, y)),
            _ => None,
        }
    }

    /// Whether the window has focus after this input. `None` if the input does
    /// not tell: the pointer also moves over a window without focus.
    pub(super) fn window_focus(&self) -> Option<bool> {
        match self {
            Input::Blur => Some(false),
            Input::Focus
            | Input::Key(_)
            | Input::Text(_)
            | Input::Navigate(_)
            | Input::PointerDown { .. } => Some(true),
            _ => None,
        }
    }
}

/// What [`Document::handle`](crate::Document::handle) tells about an input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Handled {
    /// Whether the pointer belongs to this document: it is over an element, or
    /// a press on the document is held.
    ///
    /// With [`set_pass_through`](crate::Document::set_pass_through) on, the
    /// root element and the body count only if the viewport can scroll.
    pub hit: bool,
    /// The `cursor` of the element under the pointer, with `auto` resolved to
    /// `default`. It is `default` where [`hit`](Self::hit) is false.
    pub cursor: Cursor,
    /// Whether a focused control used the key. It must then make no navigation
    /// action.
    pub key_used: bool,
}

impl Handled {
    /// The pointer does not belong to the document, and no key was used.
    pub(super) const MISS: Handled = Handled {
        hit: false,
        cursor: Cursor::Default,
        key_used: false,
    };
}

/// A mouse button.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Button {
    /// The left button.
    Primary,
    /// The right button.
    Secondary,
    /// The wheel button.
    Middle,
    /// The back button.
    Back,
    /// The forward button.
    Forward,
    /// Any other, by number.
    Other(u8),
}

/// The modifier keys that are held.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
    /// The Windows, Command or Super key.
    pub meta: bool,
}

impl Modifiers {
    /// Whether a key held with it may be a shortcut. Such a key neither
    /// navigates nor scrolls.
    pub(super) fn makes_shortcut(self) -> bool {
        self.ctrl || self.alt || self.meta
    }
}

/// A key pressed or released.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeyInput {
    /// The logical key.
    pub key: Key,
    /// The physical key, as the DOM's `code`: `"KeyA"`, `"Enter"`.
    pub code: SmolStr,
    /// Whether it was pressed rather than released.
    pub pressed: bool,
    /// Whether it is a press repeated by holding the key.
    pub repeat: bool,
    /// The modifier keys held.
    pub modifiers: Modifiers,
}

/// A logical key, named as in the DOM's `key`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    /// A key that types this text.
    Character(SmolStr),
    /// Tab.
    Tab,
    /// Enter.
    Enter,
    /// The space bar.
    Space,
    /// Escape.
    Escape,
    /// The up arrow.
    ArrowUp,
    /// The down arrow.
    ArrowDown,
    /// The left arrow.
    ArrowLeft,
    /// The right arrow.
    ArrowRight,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Home.
    Home,
    /// End.
    End,
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
    /// Any other key, by its DOM name.
    Other(SmolStr),
}

/// A navigation action. The game sends it, or [`nav_for_key`] makes it from a
/// key.
///
/// The arrow directions do more on some controls: [`Left`](Self::Left) and
/// [`Right`](Self::Right) move the caret of a text field and change a radio
/// group, a range or a closed select.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    /// Moves focus to the next element in Tab order, and after the last one to
    /// the first. With nothing focused, it goes to the first.
    Next,
    /// Moves focus to the previous element in Tab order, and before the first
    /// one to the last. With nothing focused, it goes to the last.
    Previous,
    /// Moves focus to the nearest focusable element above. With nothing
    /// focused, it goes to the first in Tab order.
    Up,
    /// As [`Up`](Self::Up), below.
    Down,
    /// As [`Up`](Self::Up), to the left.
    Left,
    /// As [`Up`](Self::Up), to the right.
    Right,
    /// Sets `:active` on the focused element, as a key does in
    /// Chromium.
    ActivatePress,
    /// Ends `:active`, and clicks the focused element if
    /// [`ActivatePress`](Self::ActivatePress) pressed it.
    ActivateRelease,
    /// Dispatches `cancel` at the focused element, or at the body.
    Cancel,
}

/// The navigation action that `key` makes in the default bindings of the
/// plugin.
///
/// | Key | Action |
/// | --- | --- |
/// | Tab, Shift+Tab, also repeated | [`Nav::Next`], [`Nav::Previous`] |
/// | an arrow, also repeated | [`Nav::Up`], [`Nav::Down`], [`Nav::Left`], [`Nav::Right`] |
/// | the first press of Enter or Space | [`Nav::ActivatePress`] |
/// | the release of Enter or Space | [`Nav::ActivateRelease`] |
/// | the first press of Escape | [`Nav::Cancel`] |
///
/// With Control, Alt or Meta held, a key makes none. PageUp, PageDown, Home
/// and End make none either: they scroll as keys.
pub fn nav_for_key(key: &KeyInput) -> Option<Nav> {
    if key.modifiers.makes_shortcut() {
        return None;
    }
    let first = key.pressed && !key.repeat;
    match key.key {
        Key::Tab if key.pressed => Some(if key.modifiers.shift {
            Nav::Previous
        } else {
            Nav::Next
        }),
        Key::ArrowUp if key.pressed => Some(Nav::Up),
        Key::ArrowDown if key.pressed => Some(Nav::Down),
        Key::ArrowLeft if key.pressed => Some(Nav::Left),
        Key::ArrowRight if key.pressed => Some(Nav::Right),
        Key::Enter | Key::Space if first => Some(Nav::ActivatePress),
        Key::Enter | Key::Space if !key.pressed => Some(Nav::ActivateRelease),
        Key::Escape if first => Some(Nav::Cancel),
        _ => None,
    }
}
