//! Compositions, commits and keys, in their order.

use super::{
    super::support::*, active, caret, commit, compose, ends, fields, preedit, press, text_target,
};
use crate::{
    EventKind, InputMode, Modifiers,
    plugin::input::{InputQueue, Step, TextMessage},
};
use bevy::input::{
    ButtonState,
    keyboard::{Key, KeyCode},
};
use glam::Vec2;

#[test]
fn textarea_receives_enter_once_and_composes_on_the_next_line() {
    let mut app = app(true);
    let entity = spawn(
        &mut app,
        0,
        "body { margin: 0 } textarea { font: 16px Ahem; padding: 0; border: 0 }",
        "<textarea id=a autofocus inputmode=email></textarea>",
    );
    window_focus(&mut app, true);
    frame(&mut app);
    let request = text_target(&app);
    assert_eq!(request.field.mode, InputMode::Email);
    assert!(request.field.multiline);
    assert_eq!(caret(&app).position, Vec2::ZERO);
    let node = element(&app, entity, "a");
    press(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    press(&mut app, KeyCode::Enter, Key::Enter);
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("a\n"));
    assert_eq!(caret(&app).position, Vec2::new(0., 16.));
    assert!(
        !seen(&mut app)
            .events
            .contains(&(entity, EventKind::Change, node))
    );
    preedit(&mut app, "ka", Some((1, 1)));
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("a\nka"));
    assert_eq!(caret(&app).position, Vec2::new(16., 16.));
    commit(&mut app, "か");
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("a\nか"));
    assert!(
        seen(&mut app)
            .events
            .contains(&(entity, EventKind::CompositionEnd, node))
    );
}

#[test]
fn an_arrow_moves_in_a_textarea_then_leaves_it_for_a_field_that_is_not_multiline() {
    let mut app = app(true);
    let entity = spawn(
        &mut app,
        0,
        "body { margin: 0 } textarea, input { display: block; font: 16px Ahem; padding: 0; border: 0 }",
        "<textarea id=a autofocus>ab\ncd</textarea><input id=b value=x>",
    );
    window_focus(&mut app, true);
    frame(&mut app);

    let [a, b] = ["a", "b"].map(|id| element(&app, entity, id));

    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    frame(&mut app);
    assert_eq!(focused(&app, entity), Some(a));
    let request = text_target(&app);
    assert!(request.field.multiline);
    assert_eq!(caret(&app).position, Vec2::new(0., 16.));
    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    frames(&mut app, 2);
    assert_eq!(focused(&app, entity), Some(b));
    let request = text_target(&app);
    assert!(!request.field.multiline);
}

#[test]
fn preedit_commit_and_delete_reach_the_field_in_key_order() {
    let (mut app, entity) = fields();
    let node = element(&app, entity, "a");
    preedit(&mut app, "мир", Some((2, 2)));
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("мир"));
    let events = seen(&mut app).events;
    for kind in [
        EventKind::CompositionStart,
        EventKind::CompositionUpdate,
        EventKind::Input,
    ] {
        assert!(events.contains(&(entity, kind, node)));
    }
    commit(&mut app, "hi");
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("hi"));
    assert!(
        seen(&mut app)
            .events
            .contains(&(entity, EventKind::CompositionEnd, node))
    );

    app.world_mut()
        .resource_mut::<InputQueue>()
        .0
        .push(Step::Text(TextMessage::DeleteSurrounding {
            before: 1,
            after: 0,
        }));
    press(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    commit(&mut app, "b");
    press(&mut app, KeyCode::KeyC, Key::Character("c".into()));
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("habc"));
}

#[test]
fn the_text_queue_orders_selection_text_keys_and_paste() {
    let (mut app, entity) = fields();
    let mut queue = app.world_mut().resource_mut::<InputQueue>();
    queue.0.extend([
        Step::Text(TextMessage::Text("abc".into())),
        Step::Text(TextMessage::SetSelection(0, 2)),
        Step::Text(TextMessage::Paste("xy".into())),
    ]);
    typed(&mut app, KeyCode::KeyZ, "z", Modifiers::default());
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("xyzc"));
    assert_eq!(text_target(&app).selection, (3, 3));
}

#[test]
fn keys_and_commits_on_both_sides_of_a_press_follow_window_order() {
    let (mut app, entity) = fields();
    compose(&mut app);
    commit(&mut app, "first");
    button(&mut app, 4., 48., ButtonState::Pressed);
    button(&mut app, 4., 48., ButtonState::Released);
    commit(&mut app, "late");
    typed(&mut app, KeyCode::KeyX, "x", Modifiers::default());
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("first"));
    assert_eq!(value(&app, entity, "b").as_deref(), Some("x"));
}

#[test]
fn blur_commits_once_even_when_the_window_regains_focus_in_the_same_frame() {
    for committed in [false, true] {
        let (mut app, entity) = fields();
        preedit(&mut app, "a", Some((1, 1)));
        frame(&mut app);
        if committed {
            commit(&mut app, "b");
            press(&mut app, KeyCode::KeyC, Key::Character("c".into()));
        }
        window_focus(&mut app, false);
        window_focus(&mut app, true);
        press(&mut app, KeyCode::KeyD, Key::Character("d".into()));
        frame(&mut app);
        assert_eq!(active(&app), None);
        assert_eq!(
            value(&app, entity, "a").as_deref(),
            Some(if committed { "bcd" } else { "ad" })
        );
        assert_eq!(ends(&mut app), 1);
        frame(&mut app);
        assert!(active(&app).is_some());
        commit(&mut app, "new");
        frame(&mut app);
        assert!(value(&app, entity, "a").unwrap().ends_with("new"));
    }
}

#[test]
fn a_commit_just_before_a_focus_loss_counts_and_one_just_after_does_not() {
    for regain in [false, true] {
        let (mut app, entity) = fields();
        compose(&mut app);
        commit(&mut app, "x");
        window_focus(&mut app, false);
        commit(&mut app, "y");
        if regain {
            window_focus(&mut app, true);
            commit(&mut app, "z");
        }
        frame(&mut app);
        assert_eq!(value(&app, entity, "a").as_deref(), Some("x"));
        assert_eq!(ends(&mut app), 1);
        assert_eq!(active(&app), None);
        frames(&mut app, 2);
        assert_eq!(active(&app).is_some(), regain);
        assert_eq!(value(&app, entity, "a").as_deref(), Some("x"));
    }
}
