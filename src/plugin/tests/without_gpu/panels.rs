//! World panels, which get the window's pointer through `UiPanelCursor`.

use super::support::*;
use crate::{
    ElementState, EventKind, HtmlUiSystems, Modifiers, Nav, UiCursor, UiNavigate, UiPanelCursor,
    plugin::input::window_pointer,
};
use bevy::{
    app::PreUpdate,
    input::{
        ButtonState,
        keyboard::{Key, KeyCode},
    },
    window::SystemCursorIcon,
};
use bevy_ecs::prelude::*;
use glam::{UVec2, Vec2};

#[test]
fn window_input_skips_a_world_panel_even_when_it_repaints_under_the_pointer() {
    let mut app = app(true);
    let (panel, screen) = stacked(&mut app);
    document_mut(&mut app, panel).size = Some(UVec2::new(400, 300));
    app.world_mut().resource_mut::<UiCursor>().fallback = SystemCursorIcon::Crosshair;
    move_to(&mut app, 10.0, 10.0);
    frame(&mut app);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Crosshair)));
    click(&mut app, 10.0, 10.0);
    assert!(!capture(&app).pointer);
    assert_eq!(key_focus(&app), None);
    assert!(!has(&app, panel, "ok", ElementState::HOVER));
    click(&mut app, 60.0, 60.0);
    assert_eq!(key_focus(&app), Some(screen));
    assert!(has(&app, screen, "bar", ElementState::HOVER));
    button(&mut app, 60.0, 60.0, ButtonState::Pressed);
    frame(&mut app);
    document_mut(&mut app, screen).size = Some(UVec2::splat(100));
    frame(&mut app);
    assert!(!has(&app, screen, "bar", ElementState::HOVER));
    assert!(!has(&app, screen, "bar", ElementState::ACTIVE));
    assert!(!capture(&app).pointer);
    assert_eq!(key_focus(&app), Some(screen));
}

#[test]
fn the_declaration_in_inject_applies_now_and_a_later_one_next_frame() {
    for late in [false, true] {
        let mut app = app(true);
        let panel = panel(&mut app, BUTTON, OK);
        let set = move |mut cursor: ResMut<UiPanelCursor>| {
            cursor.0 = Some((panel, Vec2::splat(10.)));
        };
        if late {
            app.add_systems(PreUpdate, set.after(HtmlUiSystems::Input));
        } else {
            app.add_systems(PreUpdate, set.in_set(HtmlUiSystems::Inject));
        }
        click(&mut app, 200., 100.);
        assert_eq!(key_focus(&app), (!late).then_some(panel));
        assert_eq!(capture(&app).pointer, !late);
        assert_eq!(
            cursor(&app),
            Some(Some(if late {
                SystemCursorIcon::Default
            } else {
                SystemCursorIcon::Grab
            }))
        );
        frame(&mut app);
        assert!(has(&app, panel, "ok", ElementState::HOVER));
        assert_eq!(window_pointer(app.world()), Some((panel, Vec2::splat(10.))));
        assert!(!capture(&app).screen_pointer);
    }
}

#[test]
fn each_press_hits_the_screen_first_then_the_panels_one_point() {
    let mut app = app(true);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    let panel = panel(&mut app, BUTTON, OK);
    declare(&mut app, panel, 10., 10.);
    for x in [10., 200.] {
        button(&mut app, x, 10., ButtonState::Pressed);
        button(&mut app, x, 10., ButtonState::Released);
    }
    move_to(&mut app, 200., 10.);
    frame(&mut app);
    let events = seen(&mut app).events;
    for entity in [screen, panel] {
        assert!(events.contains(&(entity, EventKind::Click, element(&app, entity, "ok"))));
    }
    assert_eq!(key_focus(&app), Some(panel));
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Grab)));
    assert!(capture(&app).pointer && !capture(&app).screen_pointer);
    declare(&mut app, panel, 300., 200.);
    frame(&mut app);
    assert!(!has(&app, panel, "ok", ElementState::HOVER));
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Default)));
    assert!(capture(&app).pointer);
    declare(&mut app, panel, 10., 10.);
    frame(&mut app);
    assert!(has(&app, panel, "ok", ElementState::HOVER));
    app.world_mut().resource_mut::<UiPanelCursor>().0 = None;
    frame(&mut app);
    assert!(!has(&app, panel, "ok", ElementState::HOVER));
    assert!(!capture(&app).pointer);
    click(&mut app, 200., 100.);
    assert_eq!(key_focus(&app), None);
}

#[test]
fn a_second_panel_press_keeps_the_edit_and_window_keys_and_navigation_follow() {
    let mut app = app(true);
    let panel = panel(
        &mut app,
        BUTTON,
        r#"<input id="t"><button id="b">B</button>"#,
    );
    declare(&mut app, panel, 10., 10.);
    click(&mut app, 250., 150.);
    assert_eq!(key_focus(&app), Some(panel));
    assert!(capture(&app).keyboard);
    typed(&mut app, KeyCode::KeyX, "x", Modifiers::default());
    frame(&mut app);
    seen(&mut app);
    click(&mut app, 250., 150.);
    assert_eq!(value(&app, panel, "t").as_deref(), Some("x"));
    assert!(
        !seen(&mut app)
            .events
            .iter()
            .any(|e| matches!(e.1, EventKind::Blur | EventKind::Change))
    );
    key(&mut app, KeyCode::Tab, Key::Tab);
    frame(&mut app);
    assert_eq!(focused(&app, panel), Some(element(&app, panel, "b")));
    write(&mut app, UiNavigate(Nav::Previous));
    frame(&mut app);
    assert_eq!(focused(&app, panel), Some(element(&app, panel, "t")));
}

#[test]
fn a_held_panel_takes_points_past_the_edge_and_keeps_the_last_when_missing() {
    let mut app = app(true);
    let other = panel(&mut app, BUTTON, OK);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    let slider = panel(
        &mut app,
        "body { margin: 0 } input { margin: 0; width: 200px; height: 30px }",
        r#"<input id="s" type="range">"#,
    );
    declare(&mut app, slider, 100., 15.);
    button(&mut app, 200., 100., ButtonState::Pressed);
    frame(&mut app);
    assert!(has(&app, slider, "s", ElementState::ACTIVE));
    declare(&mut app, slider, 500., 15.);
    move_to(&mut app, 10., 10.);
    frame(&mut app);
    assert_eq!(value(&app, slider, "s").as_deref(), Some("100"));
    for panel in [Some((other, Vec2::splat(10.))), None] {
        app.world_mut().resource_mut::<UiPanelCursor>().0 = panel;
        move_to(&mut app, 20., 10.);
        frame(&mut app);
        assert_eq!(
            window_pointer(app.world()),
            Some((slider, Vec2::new(500., 15.)))
        );
        assert!(capture(&app).pointer && !capture(&app).screen_pointer);
        assert!(!has(&app, other, "ok", ElementState::HOVER));
        assert!(!has(&app, screen, "ok", ElementState::HOVER));
    }
    button(&mut app, 200., 100., ButtonState::Released);
    frame(&mut app);
    assert!(!has(&app, slider, "s", ElementState::ACTIVE));
    assert!(!capture(&app).pointer);
}

#[test]
fn releasing_over_another_panel_leaves_the_pressed_one_and_hovers_the_new_one() {
    let mut app = app(true);
    let first = panel(&mut app, BUTTON, OK);
    let second = panel(&mut app, BUTTON, OK);
    declare(&mut app, first, 10., 10.);
    button(&mut app, 100., 100., ButtonState::Pressed);
    frame(&mut app);
    declare(&mut app, second, 20., 10.);
    move_to(&mut app, 150., 100.);
    button(&mut app, 150., 100., ButtonState::Released);
    frame(&mut app);
    assert!(!has(&app, first, "ok", ElementState::ACTIVE));
    assert!(!has(&app, first, "ok", ElementState::HOVER));
    assert!(has(&app, second, "ok", ElementState::HOVER));
    assert_eq!(key_focus(&app), Some(first));
    assert_eq!(
        window_pointer(app.world()),
        Some((second, Vec2::new(20., 10.)))
    );
}

#[test]
fn window_click_counts_and_wheel_steps_reach_the_panel() {
    let mut app = app(true);
    let panel = panel(
        &mut app,
        &format!("{BUTTON} html {{overflow:auto}} body {{height:1000px}}"),
        OK,
    );
    declare(&mut app, panel, 10., 10.);
    for _ in 0..2 {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            button(&mut app, 100., 100., state);
        }
    }
    wheel(&mut app, -1.);
    frame(&mut app);
    let ok = element(&app, panel, "ok");
    assert!(
        seen(&mut app)
            .events
            .contains(&(panel, EventKind::DblClick, ok))
    );
    assert_eq!(scrolled(&app, panel), 40.);
}

#[test]
fn a_held_panel_that_becomes_a_screen_document_drops_the_press_and_keeps_key_focus() {
    let mut app = app(true);
    let panel = panel(&mut app, BUTTON, OK);
    declare(&mut app, panel, 10., 10.);
    move_to(&mut app, 300., 200.);
    button(&mut app, 300., 200., ButtonState::Pressed);
    frame(&mut app);
    assert!(has(&app, panel, "ok", ElementState::ACTIVE));
    document_mut(&mut app, panel).size = None;
    frame(&mut app);
    // The point on the panel means nothing on the screen. There the pointer is
    // at (300, 200), over the body.
    assert!(!has(&app, panel, "ok", ElementState::ACTIVE));
    assert!(!has(&app, panel, "ok", ElementState::HOVER));
    assert!(!capture(&app).pointer && capture(&app).keyboard);
    assert_eq!(key_focus(&app), Some(panel));
    button(&mut app, 300., 200., ButtonState::Released);
    move_to(&mut app, 20., 20.);
    frame(&mut app);
    assert!(has(&app, panel, "ok", ElementState::HOVER));
    assert_eq!(window_pointer(app.world()), Some((panel, Vec2::splat(20.))));
    assert!(capture(&app).screen_pointer);
}
