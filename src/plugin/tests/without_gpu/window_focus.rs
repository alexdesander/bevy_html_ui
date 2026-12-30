//! A window that loses and regains the focus, and other windows.

use super::support::*;
use crate::{ElementState, EventKind, Owner, UiPointer, paint::Item};
use bevy::{
    app::App,
    input::{
        ButtonState,
        keyboard::{Key, KeyCode},
        mouse::MouseButton,
        touch::TouchPhase,
    },
    window::{Ime, PrimaryWindow, SystemCursorIcon, Window, WindowFocused},
};
use glam::Vec2;

#[test]
fn losing_window_focus_ends_hover_and_the_press_and_keeps_focus() {
    let mut app = app(true);
    let (top, _) = stacked(&mut app);
    frame(&mut app);
    move_to(&mut app, 10.0, 10.0);
    button(&mut app, 10.0, 10.0, ButtonState::Pressed);
    frame(&mut app);
    window_focus(&mut app, false);
    frame(&mut app);
    assert!(!has(&app, top, "ok", ElementState::ACTIVE));
    assert!(!has(&app, top, "ok", ElementState::HOVER));
    assert!(!capture(&app).pointer);
    assert_eq!(focused(&app, top), Some(element(&app, top, "ok")));
}

#[test]
fn after_losing_window_focus_a_repaint_under_the_still_pointer_gives_no_document_the_pointer() {
    let mut app = app(true);
    spawn(
        &mut app,
        0,
        "body { margin: 0 } div { width: 100px; height: 100px; cursor: pointer } div:hover { background: red }",
        r#"<div id="area"></div>"#,
    );
    frame(&mut app);
    move_to(&mut app, 10.0, 10.0);
    frame(&mut app);
    assert!(capture(&app).pointer);
    // Losing hover paints the document anew under the pointer.
    window_focus(&mut app, false);
    frame(&mut app);
    frame(&mut app);
    assert!(!capture(&app).pointer);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Default)));
}

#[test]
fn losing_window_focus_ends_a_thumb_drag_and_a_move_gives_the_pointer_back() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "html { overflow: auto } body { margin: 0; height: 3000px }",
        "",
    );
    frame(&mut app);
    // The thumb of the viewport is 30 px long, at the top of its bar.
    move_to(&mut app, 392.0, 10.0);
    button(&mut app, 392.0, 10.0, ButtonState::Pressed);
    frame(&mut app);
    move_to(&mut app, 392.0, 40.0);
    frame(&mut app);
    let offset = |app: &App| {
        let instance = instance(app, document);
        instance
            .scroll_offset(instance.scroller().unwrap())
            .unwrap()
    };
    let dragged = offset(&app);
    assert!(dragged.1 > 0.0);
    window_focus(&mut app, false);
    frame(&mut app);
    assert!(!capture(&app).pointer);
    // The button was released elsewhere, so the moves drag nothing.
    window_focus(&mut app, true);
    move_to(&mut app, 392.0, 200.0);
    frame(&mut app);
    assert_eq!(offset(&app), dragged);
    assert!(capture(&app).pointer);
    button(&mut app, 392.0, 200.0, ButtonState::Released);
    move_to(&mut app, 392.0, 250.0);
    frame(&mut app);
    assert_eq!(offset(&app), dragged);
}

#[test]
fn the_caret_shows_again_when_the_window_regains_focus() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<input id="t" autofocus value="abc">"#,
    );
    frame(&mut app);
    frame(&mut app);
    let field = element(&app, document, "t");
    // The caret's alpha: it is painted as a fill owned by the field's value.
    let caret = |app: &App| {
        let instance = instance(app, document);
        instance
            .display_list()
            .items
            .iter()
            .find_map(|item| match item {
                Item::Fill { node, color, .. } if *node == Owner::value_of(field) => Some(color[3]),
                _ => None,
            })
    };
    assert_eq!(caret(&app), Some(255));
    window_focus(&mut app, false);
    frame(&mut app);
    assert_eq!(caret(&app), Some(0));
    window_focus(&mut app, true);
    frame(&mut app);
    assert_eq!(caret(&app), Some(255));
}

#[test]
fn a_still_mouse_aims_at_a_panel_after_the_window_regains_focus() {
    let mut app = app(true);
    let panel = panel(&mut app, BUTTON, OK);
    let mut window = Window::default();
    window.set_cursor_position(Some(Vec2::splat(110.)));
    app.world_mut().spawn((window, PrimaryWindow));
    aim(&mut app, panel, |position| position - Vec2::splat(100.));
    move_to(&mut app, 110., 110.);
    frame(&mut app);
    assert!(has(&app, panel, "ok", ElementState::HOVER));
    for focused in [false, true] {
        window_focus(&mut app, focused);
        frame(&mut app);
    }
    seen(&mut app);
    for state in [ButtonState::Pressed, ButtonState::Released] {
        left_button(&mut app, state);
        frame(&mut app);
    }
    assert_eq!(
        app.world().resource::<UiPointer>().position,
        Some(Vec2::splat(110.))
    );
    let ok = element(&app, panel, "ok");
    assert!(
        seen(&mut app)
            .events
            .contains(&(panel, EventKind::Click, ok))
    );
    assert_eq!(key_focus(&app), Some(panel));
}

#[test]
fn input_of_another_window_leaves_the_documents_alone() {
    let mut app = app(true);
    let document = spawn(&mut app, 0, BUTTON, r#"<input id="t" autofocus>"#);
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let window = app.world_mut().spawn(Window::default()).id();
    frames(&mut app, 2);
    seen(&mut app);
    let position = Vec2::splat(10.);
    send(&mut app, cursor_moved(window, position));
    let pressed = ButtonState::Pressed;
    send(&mut app, mouse_button(window, MouseButton::Left, pressed));
    send(
        &mut app,
        touch_input(window, 1, TouchPhase::Started, position),
    );
    let a = Key::Character("a".into());
    send(
        &mut app,
        keyboard_input(window, KeyCode::KeyA, a, Some("a"), pressed),
    );
    send(
        &mut app,
        Ime::Commit {
            window,
            value: "b".into(),
        },
    );
    send(
        &mut app,
        WindowFocused {
            window,
            focused: false,
        },
    );
    frames(&mut app, 2);
    assert!(seen(&mut app).events.is_empty());
    assert_eq!(value(&app, document, "t").as_deref(), Some(""));
    assert!(!capture(&app).pointer && capture(&app).keyboard);
    assert_eq!(*app.world().resource::<UiPointer>(), UiPointer::default());
}
