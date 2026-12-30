//! The clocks of documents, and the events of animations and transitions.

use super::support::*;
use crate::{EventKind, NodeId, UiClock};

const GROW: &str = "@keyframes grow { from { width: 0 } to { width: 160px } } \
                    body { margin: 0 } #a { height: 10px; animation: grow 1600ms linear }";

#[test]
fn a_clock_of_speed_two_runs_a_documents_animations_twice_as_fast_and_a_paused_one_freezes_them() {
    let mut app = app(true);
    let plain = spawn(&mut app, 0, GROW, r#"<div id="a"></div>"#);
    let fast = spawn(&mut app, 0, GROW, r#"<div id="a"></div>"#);
    let paused = spawn(&mut app, 0, GROW, r#"<div id="a"></div>"#);
    app.world_mut().entity_mut(fast).insert(UiClock {
        speed: 2.0,
        paused: false,
    });
    app.world_mut().entity_mut(paused).insert(UiClock {
        speed: 1.0,
        paused: true,
    });
    frame(&mut app);
    frames(&mut app, 10);
    // 16 ms a frame: 160 ms of real time, 10 px of width per 100 ms.
    assert_eq!(width(&app, plain, "a"), 16.0);
    assert_eq!(width(&app, fast, "a"), 32.0);
    assert_eq!(width(&app, paused, "a"), 0.0);
    let work = *instance(&app, paused).work();
    frames(&mut app, 5);
    assert_eq!(*instance(&app, paused).work(), work);

    // Going on from where it stood, at its own speed.
    let mut clock = app.world_mut().get_mut::<UiClock>(paused).unwrap();
    clock.paused = false;
    clock.speed = 0.5;
    frames(&mut app, 10);
    assert_eq!(width(&app, paused, "a"), 8.0);
    assert_eq!(width(&app, plain, "a"), 40.0);
}

#[test]
fn a_hidden_documents_clock_runs_and_it_catches_up_in_one_step_when_shown() {
    let mut app = app(true);
    let css = "@keyframes grow { from { width: 0 } to { width: 160px } } \
               body { margin: 0 } #a { height: 10px; animation: grow 1600ms linear infinite }";
    let document = spawn(
        &mut app,
        0,
        css,
        r#"<div id="a" data-on-animationiteration="again"></div>"#,
    );
    frames(&mut app, 2);
    assert_eq!(seen(&mut app).motions.len(), 1, "animationstart");
    document_mut(&mut app, document).visible = false;
    frame(&mut app);
    let work = *instance(&app, document).work();
    // 4,000 ms: two iterations end while it is hidden.
    frames(&mut app, 250);
    let hidden = seen(&mut app);
    assert!(
        hidden.motions.is_empty() && hidden.actions.is_empty(),
        "{:?} {:?}",
        hidden.motions,
        hidden.actions
    );
    assert_eq!(*instance(&app, document).work(), work);

    document_mut(&mut app, document).visible = true;
    frame(&mut app);
    // 253 frames of 16 ms after the first are 4,048 ms, which is 848 ms into
    // the third iteration. Widths are laid out in 64ths of a px.
    let width = width(&app, document, "a");
    assert!((width - 84.8).abs() < 1.0 / 64.0, "{width}");
    frame(&mut app);
    let shown = seen(&mut app);
    // One event for the two iterations, as in Chromium.
    let iteration = (
        document,
        EventKind::AnimationIteration,
        "grow".to_string(),
        3.2,
    );
    assert_eq!(shown.motions, [iteration]);
    assert_eq!(shown.actions, [(document, "again".to_string(), vec![])]);
}

#[test]
fn a_transition_that_starts_in_a_hidden_document_starts_on_time_and_its_events_wait_until_shown() {
    let mut app = app(true);
    let css = "body { margin: 0 } #a { height: 10px; width: 0; transition: width 160ms linear } \
               #a.wide { width: 160px }";
    let document = spawn(&mut app, 0, css, r#"<div id="a"></div>"#);
    frame(&mut app);
    document_mut(&mut app, document).visible = false;
    frames(&mut app, 5);
    let node = element(&app, document, "a");
    let mut instance = instance_mut(&mut app, document);
    instance.dom_mut().add_class(node, "wide").unwrap();
    frame(&mut app);
    frames(&mut app, 4);
    frames(&mut app, 2);
    assert!(seen(&mut app).motions.is_empty());
    document_mut(&mut app, document).visible = true;
    frame(&mut app);
    // It started 112 ms ago at the class change, not when the document hid.
    assert_eq!(width(&app, document, "a"), 112.0);
    frame(&mut app);
    let kinds: Vec<EventKind> = seen(&mut app).motions.iter().map(|m| m.1).collect();
    assert_eq!(
        kinds,
        [EventKind::TransitionRun, EventKind::TransitionStart]
    );
}

#[test]
fn a_hidden_document_styled_every_frame_sends_on_show_what_one_step_would_send() {
    let mut app = app(true);
    let css = "@keyframes grow { from { width: 0 } to { width: 160px } } \
               body { margin: 0 } div { height: 10px } \
               #a { animation: grow 1600ms linear infinite } #b { animation: grow 1600ms linear 2 }";
    let document = spawn(
        &mut app,
        0,
        css,
        r#"<div id="a" data-on-animationiteration="again"></div><div id="b" data-on-animationiteration="again"></div><div id="c"></div>"#,
    );
    frames(&mut app, 2);
    assert_eq!(seen(&mut app).motions.len(), 2, "two animationstarts");
    document_mut(&mut app, document).visible = false;
    let c = element(&app, document, "c");
    // 4,000 ms with a change in every frame, so the hidden document is styled
    // again and again. Two iterations of each animation end, and so does #b.
    for index in 0..250 {
        let mut instance = instance_mut(&mut app, document);
        instance
            .dom_mut()
            .toggle_class(c, "odd", index % 2 == 0)
            .unwrap();
        frame(&mut app);
    }
    assert!(seen(&mut app).motions.is_empty());

    document_mut(&mut app, document).visible = true;
    frames(&mut app, 2);
    let shown = seen(&mut app);
    // As after one step: a single iteration event for the animation that runs
    // on, and only the end for the other.
    let motions: Vec<(EventKind, NodeId, f32)> = shown
        .events
        .iter()
        .zip(&shown.motions)
        .map(|(event, motion)| (event.1, event.2, motion.3))
        .collect();
    let a = element(&app, document, "a");
    let b = element(&app, document, "b");
    assert_eq!(
        motions,
        [
            (EventKind::AnimationIteration, a, 3.2),
            (EventKind::AnimationEnd, b, 3.2),
        ]
    );
    assert_eq!(shown.actions, [(document, "again".to_string(), vec![])]);
}
