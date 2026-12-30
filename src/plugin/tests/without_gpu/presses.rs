//! A held button keeps the pointer where it was pressed.

use super::support::*;
use crate::{ElementState, EventKind, UiCapture};
use bevy::{app::App, input::ButtonState, window::SystemCursorIcon};

#[test]
fn while_a_press_outside_every_document_holds_the_ui_ignores_the_pointer() {
    let mut app = app(true);
    let (top, _) = stacked(&mut app);
    frame(&mut app);
    move_to(&mut app, 200.0, 250.0);
    button(&mut app, 200.0, 250.0, ButtonState::Pressed);
    frame(&mut app);
    // A camera drag across the panel.
    move_to(&mut app, 60.0, 60.0);
    frame(&mut app);
    assert!(!has(&app, top, "panel", ElementState::HOVER));
    assert!(!capture(&app).pointer);
    assert!(seen(&mut app).events.is_empty());
    button(&mut app, 60.0, 60.0, ButtonState::Released);
    frame(&mut app);
    assert!(seen(&mut app).events.is_empty());
    move_to(&mut app, 61.0, 60.0);
    frame(&mut app);
    assert!(has(&app, top, "panel", ElementState::HOVER));
    assert!(capture(&app).pointer);
}

#[test]
fn a_press_on_a_document_keeps_the_pointer_there_until_released() {
    let mut app = app(true);
    let (top, bottom) = stacked(&mut app);
    frame(&mut app);
    move_to(&mut app, 200.0, 100.0);
    button(&mut app, 200.0, 100.0, ButtonState::Pressed);
    frame(&mut app);
    assert!(has(&app, bottom, "bar", ElementState::ACTIVE));
    // Onto the panel of the top document and onto nothing: still the bar's.
    for (x, y) in [(20.0, 20.0), (200.0, 250.0)] {
        move_to(&mut app, x, y);
        frame(&mut app);
        assert!(!has(&app, top, "panel", ElementState::HOVER));
        assert!(capture(&app).pointer);
    }
    button(&mut app, 200.0, 250.0, ButtonState::Released);
    frame(&mut app);
    assert!(!has(&app, bottom, "bar", ElementState::ACTIVE));
    assert!(!capture(&app).pointer);
}

#[test]
fn releasing_outside_the_window_clears_the_held_button() {
    let mut app = app(true);
    let doc = spawn(&mut app, 0, BUTTON, OK);
    button(&mut app, 10., 10., ButtonState::Pressed);
    frame(&mut app);
    assert!(has(&app, doc, "ok", ElementState::ACTIVE));
    leave_window(&mut app);
    frame(&mut app);
    assert!(capture(&app).pointer);
    left_button(&mut app, ButtonState::Released);
    frame(&mut app);
    assert!(!has(&app, doc, "ok", ElementState::ACTIVE));
    assert!(!capture(&app).pointer);
    assert!(
        seen(&mut app)
            .events
            .iter()
            .all(|e| e.1 != EventKind::Click)
    );
}

#[test]
fn a_document_raised_over_the_hovered_one_takes_the_pointer_at_the_next_move_and_a_press_stays_put()
{
    let mut app = app(true);
    let (top, bottom) = stacked(&mut app);
    let hovered = |app: &App| {
        (
            has(app, top, "panel", ElementState::HOVER),
            has(app, bottom, "bar", ElementState::HOVER),
        )
    };
    frame(&mut app);
    move_to(&mut app, 75.0, 75.0);
    frame(&mut app);
    assert_eq!(hovered(&app), (true, false));
    document_mut(&mut app, bottom).order = 5;
    frame(&mut app);
    assert_ne!(hovered(&app), (true, true), "never two at once");
    move_to(&mut app, 76.0, 75.0);
    frame(&mut app);
    assert_eq!(hovered(&app), (false, true));
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Move)));
    assert!(capture(&app).pointer);

    // Lowered again while pressed, it keeps the pointer until the release.
    button(&mut app, 76.0, 75.0, ButtonState::Pressed);
    frame(&mut app);
    document_mut(&mut app, bottom).order = -1;
    move_to(&mut app, 77.0, 75.0);
    frame(&mut app);
    assert_eq!(hovered(&app), (false, true));
    assert!(has(&app, bottom, "bar", ElementState::ACTIVE));
    seen(&mut app);
    button(&mut app, 77.0, 75.0, ButtonState::Released);
    frame(&mut app);
    let bar = element(&app, bottom, "bar");
    assert!(
        seen(&mut app)
            .events
            .contains(&(bottom, EventKind::Click, bar))
    );
    assert!(!has(&app, bottom, "bar", ElementState::ACTIVE));
    move_to(&mut app, 78.0, 75.0);
    frame(&mut app);
    assert_eq!(hovered(&app), (true, false));
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Pointer)));
}

#[test]
fn a_hidden_or_despawned_document_lets_go_of_hover_active_and_key_focus() {
    let mut app = app(true);
    let (top, bottom) = stacked(&mut app);
    frame(&mut app);
    move_to(&mut app, 10.0, 10.0);
    button(&mut app, 10.0, 10.0, ButtonState::Pressed);
    frame(&mut app);
    assert!(has(
        &app,
        top,
        "ok",
        ElementState::ACTIVE | ElementState::HOVER
    ));
    assert_eq!(key_focus(&app), Some(top));

    document_mut(&mut app, top).visible = false;
    frame(&mut app);
    assert!(!has(&app, top, "ok", ElementState::ACTIVE));
    assert!(!has(&app, top, "ok", ElementState::HOVER));
    assert_eq!(focused(&app, top), None);
    assert_eq!(key_focus(&app), None);
    assert_eq!(capture(&app), UiCapture::default());
    button(&mut app, 10.0, 10.0, ButtonState::Released);
    frame(&mut app);

    // The next press goes to the document below.
    click(&mut app, 10.0, 60.0);
    assert_eq!(key_focus(&app), Some(bottom));
    app.world_mut().despawn(bottom);
    frame(&mut app);
    assert_eq!(key_focus(&app), None);
    assert_eq!(capture(&app), UiCapture::default());
}
