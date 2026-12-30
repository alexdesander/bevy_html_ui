//! The messages between the game and the documents.

use crate::{Action, Event, Nav};
use bevy::input::{keyboard::KeyboardInput, mouse::MouseButton};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// An event of a document. The events of one document arrive in their order.
///
/// Events of input arrive in [`PreUpdate`](bevy::app::PreUpdate), for
/// [`Update`](bevy::app::Update) of the same frame. Events of changes from Rust
/// and of updates arrive after
/// [`HtmlUiSystems::Update`](crate::HtmlUiSystems::Update), for the next
/// frame. These are for focus, `autofocus`, `scroll`, and hover after a change
/// under the pointer.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct UiEvent {
    /// The entity of the [`UiDocument`](crate::UiDocument).
    pub document: Entity,
    /// The event.
    pub event: Event,
}

/// An action that a document sent, from a `data-on-<event>` attribute. It arrives
/// when [`UiEvent`]s do.
#[derive(Message, Debug, PartialEq)]
pub struct UiAction {
    /// The entity of the [`UiDocument`](crate::UiDocument).
    pub document: Entity,
    /// The action.
    pub action: Action,
}

/// A navigation action from the game, such as for a button of a gamepad.
///
/// It goes to the document with key focus ([`UiKeyFocus`](crate::UiKeyFocus)), in
/// the next [`HtmlUiSystems::Input`](crate::HtmlUiSystems::Input).
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiNavigate(pub Nav);

/// Input from the game for one shown document.
///
/// It is applied in [`HtmlUiSystems::Input`](crate::HtmlUiSystems::Input),
/// after the input of the window. Key focus, capture and the cursor of the window
/// stay as they are. Each document has one pointer, which it shares with the
/// window if that points at the document too.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct UiInject {
    /// The entity of a screen document or panel.
    pub document: Entity,
    /// What to send to it.
    pub input: UiInput,
}

/// Input for a document. Positions are in CSS px from the top left of its
/// viewport.
#[derive(Clone, Debug, PartialEq)]
pub enum UiInput {
    /// Move the pointer to this position.
    PointerMove(Vec2),
    /// Press a button.
    PointerDown {
        /// Where the pointer is.
        position: Vec2,
        /// The button to press.
        button: MouseButton,
    },
    /// Release a button.
    PointerUp {
        /// Where the pointer is.
        position: Vec2,
        /// The button to release.
        button: MouseButton,
    },
    /// Move the pointer away, which ends hover. Held buttons still need a
    /// release.
    PointerLeave,
    /// Scroll what is under the pointer.
    Wheel {
        /// Where the pointer is.
        position: Vec2,
        /// How far to scroll.
        delta: UiWheel,
    },
    /// A key event of Bevy. Send presses and releases of modifiers too, in order.
    Key(KeyboardInput),
    /// Navigate within this document.
    Navigate(Nav),
}

/// How far to scroll. Positive is right and down, as for
/// [`Input::Wheel`](crate::Input::Wheel).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UiWheel {
    /// CSS px.
    Pixels(Vec2),
    /// Lines of 40 CSS px.
    Lines(Vec2),
}

/// The height of a line of the wheel in CSS px, as in Chromium.
const LINE: f32 = 40.0;

impl UiWheel {
    /// The delta in CSS px, if `Pixels` counts pixels of which `scale` make one
    /// CSS px.
    pub(super) fn css_pixels(self, scale: f32) -> Vec2 {
        match self {
            Self::Pixels(delta) => delta / scale,
            Self::Lines(lines) => lines * LINE,
        }
    }
}
