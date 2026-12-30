//! Typing, shortcuts and keyboard layouts.

use super::support::*;
use crate::{EventKind, Modifiers, Nav, UiClipboard, UiNavigate};
use bevy::input::{
    ButtonState,
    keyboard::{Key, KeyCode},
};

#[test]
fn a_focused_text_field_takes_typed_text_and_its_keys_and_control_chords_type_nothing() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<input id="t" autofocus><button id="b">b</button>"#,
    );
    frame(&mut app);
    frame(&mut app);
    typed(&mut app, KeyCode::KeyA, "a", Modifiers::default());
    typed(&mut app, KeyCode::KeyB, "b", Modifiers::default());
    // Used by the field: no navigation to the button on its right.
    key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    frame(&mut app);
    // Control+B is no command of a field: it types nothing.
    typed(&mut app, KeyCode::KeyB, "b", CONTROL);
    frame(&mut app);
    let field = element(&app, document, "t");
    let instance = instance(&app, document);
    assert_eq!(instance.dom().value(field).as_deref(), Some("ab"));
    assert_eq!(instance.dom().selection_range(field), Some((1, 1)));
    assert_eq!(focused(&app, document), Some(field));
}

#[test]
fn a_chord_whose_control_is_released_in_its_frame_still_selects_and_types_nothing() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<input id="t" autofocus value="abc">"#,
    );
    frame(&mut app);
    frame(&mut app);
    typed(&mut app, KeyCode::KeyA, "a", CONTROL);
    frame(&mut app);
    let field = element(&app, document, "t");
    let instance = instance(&app, document);
    assert_eq!(instance.dom().value(field).as_deref(), Some("abc"));
    assert_eq!(instance.dom().selection_range(field), Some((0, 3)));
}

#[test]
fn a_letter_typed_before_control_goes_down_in_its_frame_is_typed_not_a_chord() {
    let mut app = app(true);
    let clipboard = SharedClipboard::default();
    app.insert_resource(UiClipboard::new(clipboard.clone()));
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<input id="t" autofocus value="abc">"#,
    );
    frame(&mut app);
    frame(&mut app);
    control_chord(&mut app, KeyCode::KeyA, "a");
    // Control is held at the end of the frame, but went down after the x.
    typed(&mut app, KeyCode::KeyX, "x", Modifiers::default());
    keyboard(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        None,
        ButtonState::Pressed,
    );
    frame(&mut app);
    assert_eq!(value(&app, document, "t").as_deref(), Some("x"));
    assert_eq!(*clipboard.0.lock().unwrap(), None);
}

#[test]
fn field_shortcuts_use_the_physical_key_on_russian_and_greek_layouts() {
    for [a, c, v, x, z, y, shifted_z] in [
        ["ф", "с", "м", "ч", "я", "н", "Я"],
        ["α", "ψ", "ω", "χ", "ζ", "υ", "Ζ"],
    ] {
        let mut app = app(true);
        let clipboard = SharedClipboard::default();
        app.insert_resource(UiClipboard::new(clipboard.clone()));
        let doc = spawn(&mut app, 0, "", "<input id=t autofocus value=abc>");
        frames(&mut app, 2);
        control_chord(&mut app, KeyCode::KeyA, a);
        control_chord(&mut app, KeyCode::KeyC, c);
        assert_eq!(clipboard.0.lock().unwrap().take().as_deref(), Some("abc"));
        assert_eq!(value(&app, doc, "t").as_deref(), Some("abc"));
        control_chord(&mut app, KeyCode::KeyX, x);
        assert_eq!(value(&app, doc, "t").as_deref(), Some(""));
        assert_eq!(clipboard.0.lock().unwrap().as_deref(), Some("abc"));
        control_chord(&mut app, KeyCode::KeyV, v);
        assert_eq!(value(&app, doc, "t").as_deref(), Some("abc"));
        control_chord(&mut app, KeyCode::KeyZ, z);
        assert_eq!(value(&app, doc, "t").as_deref(), Some(""));
        control_chord(&mut app, KeyCode::KeyY, y);
        assert_eq!(value(&app, doc, "t").as_deref(), Some("abc"));
        control_chord(&mut app, KeyCode::KeyZ, z);
        assert_eq!(value(&app, doc, "t").as_deref(), Some(""));
        typed(
            &mut app,
            KeyCode::KeyZ,
            shifted_z,
            Modifiers {
                shift: true,
                ..CONTROL
            },
        );
        frame(&mut app);
        assert_eq!(value(&app, doc, "t").as_deref(), Some("abc"));
    }
}

#[test]
fn dead_keys_leave_the_selection_for_the_composed_text() {
    let dead = Key::Dead(Some('´'));
    for (code, logical, text) in [
        (KeyCode::KeyE, Key::Character("é".into()), "é"),
        (KeyCode::Space, Key::Character("'".into()), "'"),
        // Windows types both accents on the second press of a dead key.
        (KeyCode::Quote, dead.clone(), "´´"),
    ] {
        let mut app = app(true);
        let doc = spawn(&mut app, 0, "", "<input id=t autofocus value=abc>");
        frames(&mut app, 2);
        control_chord(&mut app, KeyCode::KeyA, "a");
        text_key(
            &mut app,
            KeyCode::Quote,
            dead.clone(),
            None,
            Modifiers::default(),
        );
        frame(&mut app);
        assert_eq!(value(&app, doc, "t").as_deref(), Some("abc"));
        assert!(
            !seen(&mut app)
                .events
                .iter()
                .any(|e| e.1 == EventKind::Input)
        );
        text_key(&mut app, code, logical, Some(text), Modifiers::default());
        frame(&mut app);
        assert_eq!(value(&app, doc, "t").as_deref(), Some(text));
        let edits = seen(&mut app)
            .events
            .iter()
            .filter(|e| e.1 == EventKind::Input)
            .count();
        assert_eq!(edits, 1);
    }
}

#[test]
fn a_letter_that_cancels_a_dead_key_keeps_the_selection() {
    let mut app = app(true);
    let doc = spawn(&mut app, 0, "", "<input id=t autofocus value=abc>");
    frames(&mut app, 2);
    control_chord(&mut app, KeyCode::KeyA, "a");
    let none = Modifiers::default();
    let dead = Key::Dead(Some('´'));
    text_key(&mut app, KeyCode::Quote, dead, None, none);
    // No compose sequence joins an acute and a q, so winit gives the q no text.
    let q = Key::Character("q".into());
    text_key(&mut app, KeyCode::KeyQ, q, None, none);
    frame(&mut app);
    assert_eq!(value(&app, doc, "t").as_deref(), Some("abc"));
    typed(&mut app, KeyCode::KeyE, "e", none);
    frame(&mut app);
    assert_eq!(value(&app, doc, "t").as_deref(), Some("e"));
}

#[test]
fn altgr_types_text_without_selecting_all_or_undoing() {
    for held in [
        Modifiers::default(),
        Modifiers {
            alt: true,
            ..CONTROL
        },
    ] {
        let mut app = app(true);
        let doc = spawn(&mut app, 0, "", "<input id=t autofocus>");
        frames(&mut app, 2);
        typed(&mut app, KeyCode::KeyQ, "@", held);
        typed(&mut app, KeyCode::KeyA, "ą", held);
        typed(&mut app, KeyCode::KeyZ, "ż", held);
        frame(&mut app);
        assert_eq!(value(&app, doc, "t").as_deref(), Some("@ąż"));
    }
}

#[test]
fn a_gamepad_activation_on_a_text_field_only_clicks_it() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<input id="t" autofocus value="name"><button id="b">b</button>"#,
    );
    frame(&mut app);
    frame(&mut app);
    seen(&mut app);
    write(&mut app, UiNavigate(Nav::ActivatePress));
    frame(&mut app);
    write(&mut app, UiNavigate(Nav::ActivateRelease));
    frame(&mut app);
    let field = element(&app, document, "t");
    let kinds: Vec<_> = seen(&mut app)
        .events
        .into_iter()
        .map(|(_, kind, target)| (kind, target))
        .collect();
    assert_eq!(kinds, [(EventKind::Click, field)]);
    let instance = instance(&app, document);
    assert_eq!(instance.dom().value(field).as_deref(), Some("name"));
    assert_eq!(instance.dom().selection_range(field), Some((0, 0)));
    assert_eq!(focused(&app, document), Some(field));
}
