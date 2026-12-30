//! How events and actions reach the systems of the game.

use super::support::*;
use crate::EventKind;

#[test]
fn events_and_actions_of_input_arrive_in_the_same_frames_update() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 } button { width: 80px; height: 40px }",
        r#"<button id="buy" data-on-click="buy(2 + 1)">Buy</button>"#,
    );
    frame(&mut app);
    click(&mut app, 10.0, 10.0);
    let seen = seen(&mut app);
    let buy = element(&app, document, "buy");
    assert!(seen.events.contains(&(document, EventKind::Click, buy)));
    assert_eq!(seen.actions, [(document, "buy".to_string(), vec![3.0])]);
}

#[test]
fn events_of_rust_changes_arrive_after_the_update_for_the_next_frame() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 }",
        r#"<button id="b" data-on-focus="focused">b</button>"#,
    );
    frame(&mut app);
    let button = element(&app, document, "b");
    let mut instance = instance_mut(&mut app, document);
    assert!(instance.focus(button));
    frame(&mut app);
    assert!(seen(&mut app).events.is_empty(), "written after `Update`");
    frame(&mut app);
    let seen = seen(&mut app);
    assert!(seen.events.contains(&(document, EventKind::Focus, button)));
    assert_eq!(seen.actions, [(document, "focused".to_string(), vec![])]);
    // Rust's focus while no document held key focus gives it.
    assert_eq!(key_focus(&app), Some(document));
}

#[test]
fn a_transitionend_reaches_the_game_as_an_event_and_an_action_with_its_property() {
    let mut app = app(true);
    let css = "body { margin: 0 } #a { height: 10px; width: 0; transition: width 100ms } \
               #a.wide { width: 50px }";
    let document = spawn(
        &mut app,
        0,
        css,
        r#"<div id="a" data-on-transitionend="done(7)"></div>"#,
    );
    frame(&mut app);
    let node = element(&app, document, "a");
    let mut instance = instance_mut(&mut app, document);
    instance.dom_mut().add_class(node, "wide").unwrap();
    frames(&mut app, 10);
    let seen = seen(&mut app);
    let kinds: Vec<(EventKind, &str, f32)> = seen
        .motions
        .iter()
        .map(|(_, kind, name, elapsed)| (*kind, name.as_str(), *elapsed))
        .collect();
    assert_eq!(
        kinds,
        [
            (EventKind::TransitionRun, "width", 0.0),
            (EventKind::TransitionStart, "width", 0.0),
            (EventKind::TransitionEnd, "width", 0.1),
        ]
    );
    assert_eq!(seen.actions, [(document, "done".to_string(), vec![7.0])]);
    assert_eq!(
        seen.action_motions,
        [(EventKind::TransitionEnd, Some("width".to_string()))]
    );
}
