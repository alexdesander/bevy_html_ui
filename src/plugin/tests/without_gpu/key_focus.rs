//! Which document gets the keys, and navigation.

use super::support::*;
use crate::{ElementState, EventKind, Nav, UiCapture, UiKeyFocus, UiNavigate};
use bevy::{
    input::keyboard::{Key, KeyCode},
    window::SystemCursorIcon,
};

#[test]
fn key_focus_is_earned_by_a_press_and_a_press_on_the_game_clears_it() {
    let mut app = app(true);
    let (top, bottom) = stacked(&mut app);
    frame(&mut app);

    // No document holds key focus: Tab is the game's.
    key(&mut app, KeyCode::Tab, Key::Tab);
    frame(&mut app);
    assert_eq!((focused(&app, top), focused(&app, bottom)), (None, None));
    assert_eq!(key_focus(&app), None);
    assert!(!capture(&app).keyboard);
    assert!(seen(&mut app).events.is_empty());

    // A press on the button focuses it and gives its document key focus.
    click(&mut app, 10.0, 10.0);
    assert_eq!(key_focus(&app), Some(top));
    assert_eq!(focused(&app, top), Some(element(&app, top, "ok")));
    assert!(capture(&app).keyboard);
    assert!(seen(&mut app).keyboard_runs >= 1);

    // A press on the bar of the other document moves key focus there.
    click(&mut app, 200.0, 100.0);
    assert_eq!(key_focus(&app), Some(bottom));
    assert_eq!(focused(&app, top), None);
    assert_eq!(focused(&app, bottom), Some(element(&app, bottom, "bar")));

    // A press on the game: keys go back to it.
    click(&mut app, 200.0, 250.0);
    assert_eq!(key_focus(&app), None);
    assert_eq!(focused(&app, bottom), None);
    assert!(!capture(&app).keyboard);
    key(&mut app, KeyCode::Tab, Key::Tab);
    frame(&mut app);
    assert_eq!((focused(&app, top), focused(&app, bottom)), (None, None));

    // With key focus and nothing focused, Tab focuses the first element.
    app.world_mut().resource_mut::<UiKeyFocus>().set(top);
    key(&mut app, KeyCode::Tab, Key::Tab);
    frame(&mut app);
    assert_eq!(focused(&app, top), Some(element(&app, top, "ok")));
    assert!(has(&app, top, "ok", ElementState::FOCUS_VISIBLE));
    assert!(capture(&app).keyboard);
}

#[test]
fn an_autofocus_element_gives_its_document_key_focus() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<button id="a">a</button><button id="b" autofocus>b</button>"#,
    );
    frame(&mut app);
    assert_eq!(key_focus(&app), Some(document));
    frame(&mut app);
    assert!(capture(&app).keyboard);
    key(&mut app, KeyCode::Tab, Key::Tab);
    frame(&mut app);
    // Wrapping around from the last.
    assert_eq!(focused(&app, document), Some(element(&app, document, "a")));
}

#[test]
fn keys_navigate_only_with_the_bindings_on() {
    let mut app = app(false);
    let (top, _) = stacked(&mut app);
    frame(&mut app);
    app.world_mut().resource_mut::<UiKeyFocus>().set(top);
    key(&mut app, KeyCode::Tab, Key::Tab);
    frame(&mut app);
    assert_eq!(focused(&app, top), None);
    // The key still reaches the document.
    let body = instance(&app, top).dom().body().unwrap();
    assert!(
        seen(&mut app)
            .events
            .contains(&(top, EventKind::KeyDown, body))
    );
    write(&mut app, UiNavigate(Nav::Next));
    frame(&mut app);
    assert_eq!(focused(&app, top), Some(element(&app, top, "ok")));
}

#[test]
fn navigation_actions_reach_the_document_with_key_focus_only() {
    let mut app = app(true);
    let (top, bottom) = stacked(&mut app);
    frame(&mut app);
    write(&mut app, UiNavigate(Nav::Next));
    frame(&mut app);
    assert_eq!((focused(&app, top), focused(&app, bottom)), (None, None));

    app.world_mut().resource_mut::<UiKeyFocus>().set(bottom);
    write(&mut app, UiNavigate(Nav::Next));
    frame(&mut app);
    assert_eq!(focused(&app, top), None);
    assert_eq!(focused(&app, bottom), Some(element(&app, bottom, "bar")));

    // Moving key focus takes the old document's focus with it.
    app.world_mut().resource_mut::<UiKeyFocus>().set(top);
    write(&mut app, UiNavigate(Nav::Next));
    frame(&mut app);
    assert_eq!(focused(&app, bottom), None);
    assert_eq!(focused(&app, top), Some(element(&app, top, "ok")));
}

#[test]
fn key_focus_stays_with_a_reordered_document_and_does_not_come_back_with_a_hidden_one_shown() {
    let mut app = app(true);
    let (top, bottom) = stacked(&mut app);
    frame(&mut app);
    click(&mut app, 200.0, 120.0);
    assert_eq!(key_focus(&app), Some(bottom));
    assert_eq!(focused(&app, bottom), Some(element(&app, bottom, "bar")));
    document_mut(&mut app, bottom).order = 5;
    key(&mut app, KeyCode::Tab, Key::Tab);
    frame(&mut app);
    assert_eq!(key_focus(&app), Some(bottom));
    // The bar is the only focusable element: Tab wraps around to it.
    assert_eq!(focused(&app, bottom), Some(element(&app, bottom, "bar")));
    assert!(capture(&app).keyboard);

    document_mut(&mut app, bottom).visible = false;
    frame(&mut app);
    assert_eq!(key_focus(&app), None);
    assert_eq!(focused(&app, bottom), None);
    document_mut(&mut app, bottom).visible = true;
    frame(&mut app);
    frame(&mut app);
    assert_eq!(key_focus(&app), None);
    seen(&mut app);
    key(&mut app, KeyCode::Tab, Key::Tab);
    write(&mut app, UiNavigate(Nav::Next));
    frame(&mut app);
    assert!(seen(&mut app).events.is_empty());
    assert_eq!(focused(&app, top), None);
    assert!(!capture(&app).keyboard);
}

#[test]
fn keys_in_the_frame_their_document_is_despawned_go_to_the_game() {
    let mut app = app(true);
    let (top, _) = stacked(&mut app);
    frame(&mut app);
    click(&mut app, 10.0, 10.0);
    assert_eq!(key_focus(&app), Some(top));
    move_to(&mut app, 11.0, 10.0);
    frame(&mut app);
    seen(&mut app);
    app.world_mut().despawn(top);
    key(&mut app, KeyCode::Tab, Key::Tab);
    write(&mut app, UiNavigate(Nav::ActivatePress));
    move_to(&mut app, 12.0, 10.0);
    frame(&mut app);
    assert!(seen(&mut app).events.is_empty());
    assert_eq!(key_focus(&app), None);
    assert_eq!(capture(&app), UiCapture::default());
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Default)));
}
