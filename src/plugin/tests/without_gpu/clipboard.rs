//! Cut, copy and paste.

use super::support::*;
use crate::UiClipboard;
use bevy::input::keyboard::{Key, KeyCode};

#[test]
fn text_fields_cut_copy_and_paste_through_the_clipboard_resource() {
    let mut app = app(true);
    let clipboard = SharedClipboard::default();
    *clipboard.0.lock().unwrap() = Some("pasted".into());
    app.insert_resource(UiClipboard::new(clipboard.clone()));
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<input id="a" autofocus value="kept"><input id="b">"#,
    );
    frame(&mut app);
    frame(&mut app);
    // The paste replaces the selection.
    control_chord(&mut app, KeyCode::KeyA, "a");
    control_chord(&mut app, KeyCode::KeyV, "v");
    assert_eq!(value(&app, document, "a").as_deref(), Some("pasted"));
    control_chord(&mut app, KeyCode::KeyA, "a");
    control_chord(&mut app, KeyCode::KeyX, "x");
    assert_eq!(value(&app, document, "a").as_deref(), Some(""));
    *clipboard.0.lock().unwrap() = Some("from the game".into());
    control_chord(&mut app, KeyCode::KeyV, "v");
    control_chord(&mut app, KeyCode::KeyA, "a");
    control_chord(&mut app, KeyCode::KeyC, "c");
    assert_eq!(
        clipboard.0.lock().unwrap().as_deref(),
        Some("from the game")
    );
    assert_eq!(value(&app, document, "a").as_deref(), Some("from the game"));
}

#[test]
fn without_a_window_fields_copy_and_paste_through_a_clipboard_in_memory() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<input id="a" autofocus value="copied"><input id="b">"#,
    );
    frame(&mut app);
    frame(&mut app);
    control_chord(&mut app, KeyCode::KeyA, "a");
    control_chord(&mut app, KeyCode::KeyC, "c");
    key(&mut app, KeyCode::Tab, Key::Tab);
    frame(&mut app);
    assert_eq!(focused(&app, document), Some(element(&app, document, "b")));
    control_chord(&mut app, KeyCode::KeyV, "v");
    assert_eq!(value(&app, document, "b").as_deref(), Some("copied"));
    assert!(app.world().contains_resource::<UiClipboard>());
}

#[test]
fn panel_fields_cut_copy_and_paste_through_the_clipboard_by_window_and_raw_keys() {
    let mut app = app(true);
    let clipboard = SharedClipboard::default();
    *clipboard.0.lock().unwrap() = Some("pasted".into());
    app.insert_resource(UiClipboard::new(clipboard.clone()));
    let field = r#"<input id="t" value="kept">"#;
    let held = panel(&mut app, BUTTON, field);
    let raw = panel(&mut app, BUTTON, field);
    declare(&mut app, held, 10., 10.);
    click(&mut app, 250., 150.);
    assert_eq!(key_focus(&app), Some(held));
    control_chord(&mut app, KeyCode::KeyA, "a");
    control_chord(&mut app, KeyCode::KeyV, "v");
    assert_eq!(value(&app, held, "t").as_deref(), Some("pasted"));
    // Raw keys reach the clipboard too, without moving key focus.
    inject_click(&mut app, raw);
    for (code, letter) in [(KeyCode::KeyA, "a"), (KeyCode::KeyX, "x")] {
        inject(
            &mut app,
            raw,
            key_press(KeyCode::ControlLeft, Key::Control, None),
        );
        inject(
            &mut app,
            raw,
            key_press(code, Key::Character(letter.into()), Some(letter)),
        );
    }
    frame(&mut app);
    assert_eq!(clipboard.0.lock().unwrap().as_deref(), Some("kept"));
    assert_eq!(value(&app, raw, "t").as_deref(), Some(""));
    assert_eq!(key_focus(&app), Some(held));
    control_chord(&mut app, KeyCode::KeyV, "v");
    assert_eq!(value(&app, held, "t").as_deref(), Some("pastedkept"));
}
