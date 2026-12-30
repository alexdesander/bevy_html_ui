//! The messages of a window, as winit's backend for Bevy writes them.

use bevy::{
    app::App,
    input::{
        ButtonState,
        keyboard::{Key, KeyCode, KeyboardInput},
        mouse::{MouseButton, MouseButtonInput, MouseScrollUnit, MouseWheel},
        touch::{TouchInput, TouchPhase},
    },
    window::{CursorMoved, WindowEvent},
};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// Writes a message of a window, which the next frame reads.
pub(crate) fn send(app: &mut App, message: impl Into<WindowEvent>) {
    app.world_mut().write_message(message.into());
}

/// The mouse moved to `position`, in logical pixels.
pub(crate) fn cursor_moved(window: Entity, position: Vec2) -> CursorMoved {
    CursorMoved {
        window,
        position,
        delta: None,
    }
}

/// A button of the mouse went down or up.
pub(crate) fn mouse_button(
    window: Entity,
    button: MouseButton,
    state: ButtonState,
) -> MouseButtonInput {
    MouseButtonInput {
        window,
        button,
        state,
    }
}

/// The wheel turned by `y` of `unit`. Below 0 it scrolls down.
pub(crate) fn mouse_wheel(window: Entity, unit: MouseScrollUnit, y: f32) -> MouseWheel {
    MouseWheel {
        window,
        phase: TouchPhase::Moved,
        unit,
        x: 0.,
        y,
    }
}

/// The finger `id` did `phase` at `position`, in logical pixels.
pub(crate) fn touch_input(
    window: Entity,
    id: u64,
    phase: TouchPhase,
    position: Vec2,
) -> TouchInput {
    TouchInput {
        window,
        id,
        phase,
        position,
        force: None,
    }
}

/// A key went down or up. `text` is what it types.
pub(crate) fn keyboard_input(
    window: Entity,
    key_code: KeyCode,
    logical_key: Key,
    text: Option<&str>,
    state: ButtonState,
) -> KeyboardInput {
    KeyboardInput {
        window,
        key_code,
        logical_key,
        text: text.map(Into::into),
        state,
        repeat: false,
    }
}
