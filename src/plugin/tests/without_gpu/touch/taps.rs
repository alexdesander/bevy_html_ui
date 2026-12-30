//! Taps, and fingers that press at once.

use super::{super::support::*, SCROLL, finger, kinds};
use crate::{ElementState, EventKind, UiCapture, UiPointer, Viewport};
use bevy::{
    input::{
        ButtonState,
        touch::TouchPhase::{Canceled, Ended, Moved, Started},
    },
    window::{PrimaryWindow, Window},
};
use glam::Vec2;

#[test]
fn a_tap_waits_for_lift_in_a_scroller_then_dispatches_in_order_and_leaves() {
    let mut app = app(true);
    let doc = spawn(&mut app, 0, SCROLL, OK);
    instance_mut(&mut app, doc).set_viewport(Viewport {
        scale: 2.,
        ..VIEWPORT
    });
    frame(&mut app);
    finger(&mut app, 7, Started, 234., 50.);
    frame(&mut app);
    assert_eq!(
        capture(&app),
        UiCapture {
            pointer: true,
            screen_pointer: true,
            keyboard: false
        }
    );
    assert_eq!(key_focus(&app), None);
    assert!(kinds(&mut app).is_empty());
    finger(&mut app, 7, Moved, 250., 50.);
    frame(&mut app);
    assert!(kinds(&mut app).is_empty());
    finger(&mut app, 7, Ended, 250., 50.);
    frame(&mut app);
    assert_eq!(
        kinds(&mut app),
        [
            EventKind::PointerMove,
            EventKind::PointerDown,
            EventKind::PointerUp,
            EventKind::Click
        ]
    );
    assert_eq!(key_focus(&app), Some(doc));
    assert!(!has(&app, doc, "ok", ElementState::HOVER));
    assert!(!has(&app, doc, "ok", ElementState::ACTIVE));
    // As with a mouse, the UI has the pointer in the frame of the release.
    assert!(capture(&app).pointer && capture(&app).screen_pointer);
    frame(&mut app);
    assert!(!capture(&app).pointer);
    assert_eq!(scrolled(&app, doc), 0.);
}

#[test]
fn a_held_button_ignores_the_second_finger_and_cancel_never_clicks() {
    let mut app = app(true);
    let doc = spawn(&mut app, 0, BUTTON, OK);
    finger(&mut app, 7, Started, 15., 15.);
    finger(&mut app, 8, Started, 300., 200.);
    frame(&mut app);
    assert_eq!(
        kinds(&mut app),
        [EventKind::PointerMove, EventKind::PointerDown]
    );
    assert!(has(&app, doc, "ok", ElementState::ACTIVE));
    assert!(capture(&app).pointer);
    finger(&mut app, 8, Ended, 15., 15.);
    frame(&mut app);
    assert!(has(&app, doc, "ok", ElementState::ACTIVE));
    assert!(kinds(&mut app).is_empty());
    finger(&mut app, 7, Canceled, 15., 15.);
    frame(&mut app);
    assert!(kinds(&mut app).is_empty());
    assert!(!has(&app, doc, "ok", ElementState::ACTIVE));
    assert!(!has(&app, doc, "ok", ElementState::HOVER));
    frame(&mut app);
    assert!(!capture(&app).pointer);
    finger(&mut app, 9, Started, 200., 120.);
    finger(&mut app, 9, Moved, 10., 10.);
    frame(&mut app);
    assert!(!capture(&app).pointer);
    finger(&mut app, 9, Ended, 10., 10.);
    frame(&mut app);
    assert!(kinds(&mut app).is_empty());
    assert_eq!(key_focus(&app), None);
}

#[test]
fn the_range_scrollbar_and_focused_editor_drag_immediately_in_a_scroller() {
    let mut app = app(true);
    let doc = spawn(
        &mut app,
        0,
        &format!(
            "{SCROLL}input{{display:block;width:160px;height:30px;font:12px Ahem;margin:0;padding:0;border:0}}"
        ),
        "<input id=r type=range value=0><input id=t value=abcdef>",
    );
    finger(&mut app, 0, Started, 18., 15.);
    frame(&mut app);
    assert!(kinds(&mut app).contains(&EventKind::PointerDown));
    finger(&mut app, 0, Moved, 150., 15.);
    finger(&mut app, 0, Ended, 150., 15.);
    frame(&mut app);
    assert!(value(&app, doc, "r").unwrap().parse::<f32>().unwrap() > 80.);
    finger(&mut app, 1, Started, 3., 43.);
    finger(&mut app, 1, Ended, 3., 43.);
    frame(&mut app);
    let field = element(&app, doc, "t");
    assert_eq!(focused(&app, doc), Some(field));
    seen(&mut app);
    finger(&mut app, 2, Started, 3., 43.);
    frame(&mut app);
    assert!(kinds(&mut app).contains(&EventKind::PointerDown));
    finger(&mut app, 2, Moved, 65., 43.);
    finger(&mut app, 2, Ended, 65., 43.);
    frame(&mut app);
    let instance = instance(&app, doc);
    assert!(instance.dom().selection_range(field).unwrap().1 > 3);
    assert!(instance.scrollbar_at(395., 20.).is_some());
    finger(&mut app, 3, Started, 395., 20.);
    finger(&mut app, 3, Moved, 395., 55.);
    frame(&mut app);
    assert!(scrolled(&app, doc) > 40.);
    finger(&mut app, 3, Ended, 395., 55.);
    frames(&mut app, 2);
    assert!(!capture(&app).pointer);
}

#[test]
fn two_taps_of_one_frame_both_land_on_the_panel() {
    let mut app = app(true);
    let panel = panel(&mut app, BUTTON, OK);
    declare(&mut app, panel, 10., 10.);
    for id in [1, 2] {
        finger(&mut app, id, Started, 200., 100.);
        finger(&mut app, id, Ended, 200., 100.);
    }
    frame(&mut app);
    let clicks = kinds(&mut app);
    let clicks = clicks.iter().filter(|&&kind| kind == EventKind::Click);
    assert_eq!(clicks.count(), 2);
    assert!(capture(&app).pointer && !capture(&app).screen_pointer);
}

#[test]
fn inject_aims_at_a_panel_with_the_logical_position_through_lift() {
    let mut app = app(true);
    let panel = panel(&mut app, BUTTON, OK);
    aim(&mut app, panel, |position| position - Vec2::splat(100.));
    finger(&mut app, 4, Started, 110., 115.);
    frame(&mut app);
    assert!(capture(&app).pointer && !capture(&app).screen_pointer);
    assert!(has(&app, panel, "ok", ElementState::ACTIVE));
    finger(&mut app, 4, Ended, 112., 115.);
    // A compatibility mouse event in the same frame must not displace the lift.
    move_to(&mut app, 280., 270.);
    frame(&mut app);
    assert_eq!(
        *app.world().resource::<UiPointer>(),
        UiPointer {
            position: Some(Vec2::new(112., 115.)),
            touch: Some(4)
        }
    );
    assert!(kinds(&mut app).contains(&EventKind::Click));
    assert!(!has(&app, panel, "ok", ElementState::HOVER));
    frame(&mut app);
    assert_eq!(*app.world().resource::<UiPointer>(), UiPointer::default());
}

#[test]
fn a_hidden_textarea_without_a_scrollable_parent_presses_at_once() {
    let mut app = app(true);
    let doc = spawn(
        &mut app,
        0,
        "body{margin:0} textarea{display:block;width:200px;height:60px;overflow:hidden}",
        "<textarea id=t>1\n2\n3\n4\n5\n6\n7\n8\n9\n10</textarea>",
    );
    finger(&mut app, 1, Started, 50., 30.);
    frame(&mut app);
    assert!(kinds(&mut app).contains(&EventKind::PointerDown));
    assert_eq!(key_focus(&app), Some(doc));
}

#[test]
fn a_still_cursor_takes_over_after_the_lift_frame() {
    let mut app = app(true);
    let mut window = Window::default();
    let mouse = Vec2::new(110., 115.);
    window.set_cursor_position(Some(mouse));
    app.world_mut().spawn((window, PrimaryWindow));
    move_to(&mut app, mouse.x, mouse.y);
    frame(&mut app);
    finger(&mut app, 4, Started, 30., 40.);
    finger(&mut app, 4, Ended, 32., 40.);
    frame(&mut app);
    assert_eq!(
        app.world().resource::<UiPointer>().position,
        Some(Vec2::new(32., 40.))
    );
    frame(&mut app);
    assert_eq!(
        *app.world().resource::<UiPointer>(),
        UiPointer {
            position: Some(mouse),
            touch: None
        }
    );
}

#[test]
fn a_touch_takes_over_from_a_held_mouse_whose_press_ends_without_a_click() {
    let mut app = app(true);
    let doc = spawn(&mut app, 0, BUTTON, OK);
    button(&mut app, 10., 10., ButtonState::Pressed);
    frame(&mut app);
    assert!(has(&app, doc, "ok", ElementState::ACTIVE));
    kinds(&mut app);
    finger(&mut app, 1, Started, 200., 200.);
    frame(&mut app);
    assert!(!has(&app, doc, "ok", ElementState::ACTIVE));
    assert!(!capture(&app).pointer);
    // The mouse does nothing while the finger is down.
    move_to(&mut app, 20., 10.);
    button(&mut app, 20., 10., ButtonState::Released);
    frame(&mut app);
    finger(&mut app, 1, Ended, 200., 200.);
    frame(&mut app);
    assert!(kinds(&mut app).is_empty());
    click(&mut app, 10., 10.);
    assert!(kinds(&mut app).contains(&EventKind::Click));
}

#[test]
fn losing_window_focus_ends_a_touch_for_good() {
    for (css, body) in [(BUTTON, OK), (SCROLL, OK)] {
        let mut app = app(true);
        let doc = spawn(&mut app, 0, css, body);
        finger(&mut app, 1, Started, 10., 10.);
        frame(&mut app);
        kinds(&mut app);
        window_focus(&mut app, false);
        frame(&mut app);
        assert!(!has(&app, doc, "ok", ElementState::ACTIVE));
        assert!(!capture(&app).pointer);
        assert_eq!(*app.world().resource::<UiPointer>(), UiPointer::default());
        window_focus(&mut app, true);
        finger(&mut app, 1, Moved, 12., 10.);
        finger(&mut app, 1, Ended, 12., 10.);
        frame(&mut app);
        assert!(kinds(&mut app).is_empty());
        finger(&mut app, 2, Started, 10., 10.);
        finger(&mut app, 2, Ended, 10., 10.);
        frame(&mut app);
        assert!(kinds(&mut app).contains(&EventKind::Click));
    }
}

#[test]
fn a_touch_that_turns_non_finite_ends_without_a_click() {
    let mut app = app(true);
    let doc = spawn(&mut app, 0, BUTTON, OK);
    finger(&mut app, 1, Started, f32::NAN, 10.);
    frame(&mut app);
    assert!(kinds(&mut app).is_empty());
    finger(&mut app, 2, Started, 10., 10.);
    frame(&mut app);
    assert!(has(&app, doc, "ok", ElementState::ACTIVE));
    kinds(&mut app);
    finger(&mut app, 2, Moved, 10., f32::INFINITY);
    frame(&mut app);
    let pointer = app.world().resource::<UiPointer>();
    assert_eq!(pointer.position, Some(Vec2::splat(10.)));
    finger(&mut app, 2, Ended, 10., 10.);
    frame(&mut app);
    assert!(kinds(&mut app).is_empty());
    assert!(!has(&app, doc, "ok", ElementState::ACTIVE));
    assert!(!capture(&app).pointer);
}
