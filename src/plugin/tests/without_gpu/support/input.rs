use super::{cursor_moved, frame, keyboard_input, mouse_button, mouse_wheel, send, spawn};
use crate::{HtmlUiSystems, Modifiers, UiInject, UiInput, UiPanelCursor, UiPointer};
use bevy::{
    app::{App, PreUpdate},
    input::{
        ButtonState,
        keyboard::{Key, KeyCode},
        mouse::{MouseButton, MouseScrollUnit},
    },
    window::{CursorLeft, PrimaryWindow, WindowEvent, WindowFocused},
};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// The window, or the placeholder that stands for it in an app without one.
pub(crate) fn window_id(app: &mut App) -> Entity {
    let world = app.world_mut();
    world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .unwrap_or(Entity::PLACEHOLDER)
}

/// Writes a message that is not one of a window.
pub(crate) fn write<M: Message>(app: &mut App, message: M) {
    app.world_mut().write_message(message);
}

// The mouse.

/// Moves the mouse.
pub(crate) fn move_to(app: &mut App, x: f32, y: f32) {
    let window = window_id(app);
    send(app, cursor_moved(window, Vec2::new(x, y)));
}

/// Moves the mouse out of the window.
pub(crate) fn leave_window(app: &mut App) {
    let window = window_id(app);
    send(app, CursorLeft { window });
}

/// Presses or releases the left button where the mouse is.
pub(crate) fn left_button(app: &mut App, state: ButtonState) {
    let window = window_id(app);
    send(app, mouse_button(window, MouseButton::Left, state));
}

/// Presses or releases the left button at `(x, y)`, after a move if the mouse is
/// not there yet.
pub(crate) fn button(app: &mut App, x: f32, y: f32, state: ButtonState) {
    let point = Vec2::new(x, y);
    let mut position = app.world().resource::<UiPointer>().position;
    for event in app
        .world()
        .resource::<Messages<WindowEvent>>()
        .iter_current_update_messages()
    {
        if let WindowEvent::CursorMoved(moved) = event {
            position = Some(moved.position);
        }
    }
    if position != Some(point) {
        move_to(app, x, y);
    }
    left_button(app, state);
}

/// Moves to `(x, y)`, presses and releases the left button, and runs a frame.
pub(crate) fn click(app: &mut App, x: f32, y: f32) {
    move_to(app, x, y);
    button(app, x, y, ButtonState::Pressed);
    button(app, x, y, ButtonState::Released);
    frame(app);
}

/// Turns the wheel by `lines`. Below 0 it scrolls down, by 40 px a line.
pub(crate) fn wheel(app: &mut App, lines: f32) {
    let window = window_id(app);
    send(app, mouse_wheel(window, MouseScrollUnit::Line, lines));
}

/// Spawns a document that scrolls, moves the mouse over it, turns the wheel by
/// three lines and runs a frame.
pub(crate) fn wheeled(app: &mut App) -> Entity {
    let document = spawn(
        app,
        0,
        "html { overflow: auto } body { margin: 0; height: 1000px }",
        "",
    );
    frame(app);
    move_to(app, 10.0, 10.0);
    frame(app);
    wheel(app, -3.0);
    frame(app);
    document
}

/// Gives the window the focus, or takes it away.
pub(crate) fn window_focus(app: &mut App, focused: bool) {
    let window = window_id(app);
    send(app, WindowFocused { window, focused });
}

// The keyboard.

/// Control held down.
pub(crate) const CONTROL: Modifiers = Modifiers {
    ctrl: true,
    shift: false,
    alt: false,
    meta: false,
};

/// Presses or releases a key.
pub(crate) fn keyboard(
    app: &mut App,
    key_code: KeyCode,
    logical_key: Key,
    text: Option<&str>,
    state: ButtonState,
) {
    let window = window_id(app);
    send(
        app,
        keyboard_input(window, key_code, logical_key, text, state),
    );
}

/// Presses and releases a key that types nothing.
pub(crate) fn key(app: &mut App, code: KeyCode, key: Key) {
    text_key(app, code, key, None, Modifiers::default());
}

/// Presses and releases a key that types `text`, while `modifiers` are held.
pub(crate) fn typed(app: &mut App, code: KeyCode, text: &str, modifiers: Modifiers) {
    text_key(
        app,
        code,
        Key::Character(text.into()),
        Some(text),
        modifiers,
    );
}

/// Presses and releases Control and a letter, then runs a frame.
pub(crate) fn control_chord(app: &mut App, code: KeyCode, letter: &str) {
    typed(app, code, letter, CONTROL);
    frame(app);
}

/// Presses the modifiers and the key, and releases the key and the modifiers.
/// The Alt key is the right one, which is AltGr.
pub(crate) fn text_key(
    app: &mut App,
    code: KeyCode,
    logical: Key,
    text: Option<&str>,
    modifiers: Modifiers,
) {
    for state in [ButtonState::Pressed, ButtonState::Released] {
        if !state.is_pressed() {
            keyboard(app, code, logical.clone(), None, state);
        }
        for (down, code, key) in [
            (modifiers.ctrl, KeyCode::ControlLeft, Key::Control),
            (modifiers.shift, KeyCode::ShiftLeft, Key::Shift),
            (modifiers.alt, KeyCode::AltRight, Key::AltGraph),
        ] {
            if down {
                keyboard(app, code, key, None, state);
            }
        }
        if state.is_pressed() {
            keyboard(app, code, logical.clone(), text, state);
        }
    }
}

// The game: panels and injected input.

/// Says that the window's pointer is at `(x, y)` of a panel, as a game does after
/// a ray cast.
pub(crate) fn declare(app: &mut App, panel: Entity, x: f32, y: f32) {
    app.world_mut().resource_mut::<UiPanelCursor>().0 = Some((panel, Vec2::new(x, y)));
}

/// Declares the pointer on a panel in every frame, where `project` puts it, as
/// the README says a game aims.
pub(crate) fn aim(app: &mut App, panel: Entity, project: fn(Vec2) -> Vec2) {
    app.add_systems(
        PreUpdate,
        (move |pointer: Res<UiPointer>, mut cursor: ResMut<UiPanelCursor>| {
            cursor.0 = pointer.position.map(|position| (panel, project(position)));
        })
        .in_set(HtmlUiSystems::Inject),
    );
}

/// Sends input to one document.
pub(crate) fn inject(app: &mut App, document: Entity, input: UiInput) {
    write(app, UiInject { document, input });
}

/// Sends a click at (10, 10) to one document.
pub(crate) fn inject_click(app: &mut App, entity: Entity) {
    let position = Vec2::splat(10.);
    let button = MouseButton::Left;
    inject(app, entity, UiInput::PointerDown { position, button });
    inject(app, entity, UiInput::PointerUp { position, button });
}

/// The press of a key, to send to one document.
pub(crate) fn key_press(code: KeyCode, logical_key: Key, text: Option<&str>) -> UiInput {
    let window = Entity::PLACEHOLDER;
    UiInput::Key(keyboard_input(
        window,
        code,
        logical_key,
        text,
        ButtonState::Pressed,
    ))
}
