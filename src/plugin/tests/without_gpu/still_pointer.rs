//! Documents that change under a pointer that does not move.

use super::support::*;
use crate::{ElementState, EventKind, UiCapture, plugin::input::window_pointer};
use bevy::window::SystemCursorIcon;
use glam::{UVec2, Vec2};

#[test]
fn capture_follows_a_screen_document_shown_and_hidden_under_a_still_mouse() {
    let mut app = app(true);
    move_to(&mut app, 10., 10.);
    frame(&mut app);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    frame(&mut app);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Grab)));
    seen(&mut app);
    frame(&mut app);
    assert!(capture(&app).pointer && capture(&app).screen_pointer);
    let shown = seen(&mut app);
    assert_eq!(shown.pointer_runs, 1);
    assert!(shown.events.is_empty());
    assert!(!has(&app, screen, "ok", ElementState::HOVER));

    document_mut(&mut app, screen).visible = false;
    frame(&mut app);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Default)));
    seen(&mut app);
    frame(&mut app);
    assert_eq!(capture(&app), UiCapture::default());
    assert_eq!(seen(&mut app).pointer_runs, 0);
}

#[test]
fn capture_and_cursor_follow_a_layout_change_under_a_still_pointer() {
    let mut app = app(true);
    let (top, bottom) = stacked(&mut app);
    frame(&mut app);
    move_to(&mut app, 60.0, 60.0);
    frame(&mut app);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Pointer)));

    // The panel goes: the bar below it takes the pointer.
    let panel = element(&app, top, "panel");
    let mut instance = instance_mut(&mut app, top);
    instance.dom_mut().remove(panel);
    frame(&mut app);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Move)));
    frame(&mut app);
    assert!(capture(&app).pointer);

    seen(&mut app);

    // The bar goes too: the game has the pointer.
    let bar = element(&app, bottom, "bar");
    let mut instance = instance_mut(&mut app, bottom);
    instance.dom_mut().remove(bar);
    frame(&mut app);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Default)));
    frame(&mut app);
    assert!(!capture(&app).pointer);
    assert_eq!(seen(&mut app).pointer_runs, 1);
}

#[test]
fn a_world_panel_painted_anew_under_a_still_pointer_does_not_take_it() {
    let mut app = app(true);
    let (panel, _) = stacked(&mut app);
    document_mut(&mut app, panel).size = Some(UVec2::new(400, 300));
    move_to(&mut app, 70.0, 10.0);
    frame(&mut app);
    assert!(!capture(&app).pointer);
    let node = element(&app, panel, "panel");
    let mut instance = instance_mut(&mut app, panel);
    instance
        .dom_mut()
        .set_style_property(node, "width", "200px")
        .unwrap();
    for _ in 0..2 {
        frame(&mut app);
        assert!(!capture(&app).pointer);
        assert!(!has(&app, panel, "panel", ElementState::HOVER));
        assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Default)));
    }
}

#[test]
fn a_still_pointer_stays_where_it_is_while_other_documents_repaint_or_take_focus() {
    for on_panel in [false, true] {
        let mut app = app(true);
        let (screen, other) = stacked(&mut app);
        let panel = panel(&mut app, BUTTON, OK);
        declare(&mut app, panel, 10., 10.);
        let (owner, id, x, y) = if on_panel {
            (panel, "ok", 300., 250.)
        } else {
            (screen, "panel", 70., 70.)
        };
        move_to(&mut app, x, y);
        frame(&mut app);
        frame(&mut app);
        assert!(has(&app, owner, id, ElementState::HOVER));
        let icon = cursor(&app);
        seen(&mut app);

        let bar = element(&app, other, "bar");
        let ok = element(&app, panel, "ok");
        for step in 0..3 {
            let changed = if step == 1 { panel } else { other };
            let mut instance = instance_mut(&mut app, changed);
            match step {
                0 => instance.dom_mut().set_style_property(bar, "height", "90px"),
                1 => instance.dom_mut().set_style_property(ok, "height", "50px"),
                _ => {
                    instance.focus(bar);
                    Ok(())
                }
            }
            .unwrap();
            for _ in 0..2 {
                frame(&mut app);
                assert!(has(&app, owner, id, ElementState::HOVER), "step {step}");
                assert_eq!(cursor(&app), icon, "step {step}");
                assert!(capture(&app).pointer, "step {step}");
                assert_eq!(capture(&app).screen_pointer, !on_panel, "step {step}");
            }
        }
        assert_eq!(key_focus(&app), Some(other));
        let events = seen(&mut app).events;
        assert!(
            !events
                .iter()
                .any(|event| matches!(event.1, EventKind::PointerEnter | EventKind::PointerLeave)),
            "{events:?}"
        );
    }
}

#[test]
fn a_screen_document_shown_over_a_panel_takes_the_still_pointer_and_gives_it_back_when_hidden() {
    let mut app = app(true);
    let panel = panel(&mut app, BUTTON, OK);
    declare(&mut app, panel, 10., 10.);
    move_to(&mut app, 70., 70.);
    frame(&mut app);
    assert!(has(&app, panel, "ok", ElementState::HOVER));

    let (screen, below) = stacked(&mut app);
    frame(&mut app);
    assert!(!has(&app, panel, "ok", ElementState::HOVER));
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Pointer)));
    assert_eq!(
        window_pointer(app.world()),
        Some((screen, Vec2::splat(70.)))
    );

    document_mut(&mut app, screen).visible = false;
    app.world_mut().despawn(below);
    frame(&mut app);
    assert_eq!(window_pointer(app.world()), Some((panel, Vec2::splat(10.))));
    frame(&mut app);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Grab)));
    assert!(capture(&app).pointer && !capture(&app).screen_pointer);
}
