//! Input that the game sends to one document with `UiInject`.

use super::support::*;
use crate::{
    ElementState, EventKind, Modifiers, Nav, UiCapture, UiDocument, UiEvent, UiInput, UiWheel,
    Viewport,
    plugin::input::window_pointer,
    test_support::{LayOut, log::Log},
};
use bevy::{
    app::App,
    input::{
        ButtonState,
        keyboard::{Key, KeyCode},
    },
    window::SystemCursorIcon,
};
use bevy_ecs::prelude::*;
use glam::{UVec2, Vec2};
use tracing::Level;

#[test]
fn raw_focus_text_and_navigation_leave_the_window_alone() {
    for bind in [false, true] {
        let mut app = app(bind);
        let panel = panel(
            &mut app,
            BUTTON,
            r#"<input id="t"><button id="b">B</button>"#,
        );
        inject_click(&mut app, panel);
        inject(
            &mut app,
            panel,
            key_press(KeyCode::KeyA, Key::Character("a".into()), Some("a")),
        );
        inject(&mut app, panel, key_press(KeyCode::Tab, Key::Tab, None));
        frames(&mut app, 2);
        assert_eq!(value(&app, panel, "t").as_deref(), Some("a"));
        assert_eq!(
            focused(&app, panel),
            Some(element(&app, panel, if bind { "b" } else { "t" }))
        );
        assert_eq!(capture(&app), UiCapture::default());
        assert_eq!(key_focus(&app), None);
        assert_eq!(window_pointer(app.world()), None);
        assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Default)));
        let screen = spawn(&mut app, 0, BUTTON, OK);
        click(&mut app, 10., 10.);
        let before = capture(&app);
        inject(&mut app, panel, UiInput::Navigate(Nav::Next));
        frame(&mut app);
        assert_eq!(
            focused(&app, panel),
            Some(element(&app, panel, if bind { "t" } else { "b" }))
        );
        assert_eq!(key_focus(&app), Some(screen));
        assert_eq!(capture(&app), before);
        assert_eq!(
            window_pointer(app.world()),
            Some((screen, Vec2::splat(10.)))
        );
    }
}

#[test]
fn raw_input_reaches_a_document_after_the_frames_window_input() {
    let mut app = app(true);
    let panel = panel(&mut app, BUTTON, r#"<input id="t">"#);
    declare(&mut app, panel, 10., 10.);
    click(&mut app, 250., 150.);
    assert_eq!(key_focus(&app), Some(panel));
    // The raw key is written first, the window's after it, in one frame.
    inject(
        &mut app,
        panel,
        key_press(KeyCode::KeyB, Key::Character("b".into()), Some("b")),
    );
    typed(&mut app, KeyCode::KeyA, "a", Modifiers::default());
    frame(&mut app);
    assert_eq!(value(&app, panel, "t").as_deref(), Some("ab"));
}

#[test]
fn raw_moves_merge_and_clicks_count_per_document_with_window_modifiers() {
    let mut app = app(true);
    let panel = panel(&mut app, BUTTON, OK);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    keyboard(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        None,
        ButtonState::Pressed,
    );
    for entity in [panel, screen, panel] {
        inject(&mut app, entity, UiInput::PointerMove(Vec2::splat(5.)));
    }
    for entity in [screen, panel, screen] {
        inject_click(&mut app, entity);
    }
    frame(&mut app);
    let events = seen(&mut app).events;
    let count = |entity, kind| {
        events
            .iter()
            .filter(|e| e.0 == entity && e.1 == kind)
            .count()
    };
    assert_eq!(count(panel, EventKind::PointerMove), 1);
    assert_eq!(count(screen, EventKind::PointerMove), 1);
    assert_eq!(count(screen, EventKind::DblClick), 1);
    assert_eq!(count(panel, EventKind::DblClick), 0);
    let messages = app.world().resource::<Messages<UiEvent>>();
    assert!(
        messages
            .get_cursor()
            .read(messages)
            .any(|e| e.event.kind == EventKind::Click && e.event.info.modifiers.ctrl)
    );
    assert_eq!(capture(&app), UiCapture::default());
    assert_eq!(key_focus(&app), None);
}

#[test]
fn raw_points_are_css_pixels_and_only_screen_roots_let_them_pass() {
    let mut app = app(true);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    let panel = panel(&mut app, BUTTON, OK);
    for entity in [screen, panel] {
        document_mut(&mut app, entity).scale = Some(2.);
        let mut instance = instance_mut(&mut app, entity);
        instance.set_viewport(Viewport {
            scale: 2.,
            ..VIEWPORT
        });
        instance.paint();
        inject(&mut app, entity, UiInput::PointerMove(Vec2::new(120., 10.)));
    }
    frame(&mut app);
    let moves: Vec<_> = seen(&mut app)
        .events
        .into_iter()
        .filter(|e| e.1 == EventKind::PointerMove)
        .map(|e| e.0)
        .collect();
    assert_eq!(moves, [panel]);
    assert!(!has(&app, panel, "ok", ElementState::HOVER));
    assert!(!has(&app, screen, "ok", ElementState::HOVER));
    move_to(&mut app, 120., 10.);
    frame(&mut app);
    assert_eq!(
        window_pointer(app.world()),
        Some((screen, Vec2::new(60., 5.)))
    );
    assert!(capture(&app).screen_pointer);
}

#[test]
fn raw_overflow_drops_only_moves_and_wheels_for_one_frame_on_one_document() {
    let mut app = app(true);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    let panel = panel(
        &mut app,
        "html {overflow:auto} body {margin:0; height:1000px}",
        r#"<input id="t">"#,
    );
    let position = Vec2::splat(10.);
    let wheel = |delta| UiInput::Wheel { position, delta };
    for _ in 0..1024 {
        inject(&mut app, panel, UiInput::PointerLeave);
    }
    inject(&mut app, panel, wheel(UiWheel::Lines(Vec2::Y)));
    inject(&mut app, panel, UiInput::PointerMove(position));
    inject(&mut app, screen, UiInput::PointerMove(position));
    inject_click(&mut app, panel);
    inject(
        &mut app,
        panel,
        key_press(KeyCode::KeyA, Key::Character("a".into()), Some("a")),
    );
    inject(&mut app, panel, UiInput::PointerLeave);
    frame(&mut app);
    assert_eq!(value(&app, panel, "t").as_deref(), Some("a"));
    assert!(!has(&app, panel, "t", ElementState::HOVER));
    assert!(!has(&app, panel, "t", ElementState::ACTIVE));
    assert_eq!(scrolled(&app, panel), 0.);
    let events = seen(&mut app).events;
    assert!(
        !events
            .iter()
            .any(|e| e.0 == panel && e.1 == EventKind::PointerMove)
    );
    assert!(has(&app, screen, "ok", ElementState::HOVER));
    inject(&mut app, panel, wheel(UiWheel::Lines(Vec2::Y)));
    inject(&mut app, panel, wheel(UiWheel::Pixels(Vec2::Y * 7.)));
    frame(&mut app);
    assert_eq!(scrolled(&app, panel), 47.);
}

#[test]
fn the_raw_wheel_step_that_is_the_1024th_input_is_kept_and_the_next_dropped() {
    let mut app = app(true);
    let panel = panel(
        &mut app,
        "html {overflow:auto} body {margin:0; height:1000px}",
        "",
    );
    let wheel = UiInput::Wheel {
        position: Vec2::splat(10.),
        delta: UiWheel::Lines(Vec2::Y),
    };
    for _ in 0..1023 {
        inject(&mut app, panel, UiInput::PointerLeave);
    }
    inject(&mut app, panel, wheel.clone());
    inject(&mut app, panel, wheel);
    frame(&mut app);
    assert_eq!(scrolled(&app, panel), 40.);
}

#[test]
fn unshown_hidden_and_rebuilt_trees_get_no_input_and_a_rebuild_releases_the_old_tree() {
    let mut app = app(true);
    let html =
        r#"<!DOCTYPE html><html><head></head><body><button id="b">OK</button></body></html>"#;
    let first = add_source(&mut app, "test.html", html);
    let panel = app
        .world_mut()
        .spawn(UiDocument::panel(first, UVec2::new(400, 300)))
        .id();
    let build = |app: &mut App| {
        rebuild(app, panel);
        assert_eq!(instance(app, panel).viewport_size(), Vec2::new(400., 300.));
    };
    build(&mut app);
    declare(&mut app, panel, 15., 15.);
    let ignored = |app: &mut App| {
        inject_click(app, panel);
        inject(app, panel, UiInput::Navigate(Nav::Next));
        click(app, 50., 50.);
        assert_eq!(focused(app, panel), None);
        assert_eq!(key_focus(app), None);
        assert_eq!(capture(app), UiCapture::default());
    };
    ignored(&mut app);
    instance_mut(&mut app, panel).mark_shown();
    document_mut(&mut app, panel).visible = false;
    ignored(&mut app);
    document_mut(&mut app, panel).visible = true;
    button(&mut app, 50., 50., ButtonState::Pressed);
    frame(&mut app);
    assert!(capture(&app).keyboard && capture(&app).pointer);
    let old = element(&app, panel, "b");
    let next = add_source(&mut app, "test.html", html);
    document_mut(&mut app, panel).source = next;
    build(&mut app);
    assert_eq!(window_pointer(app.world()), None);
    assert_eq!(key_focus(&app), None);
    assert_eq!(capture(&app), UiCapture::default());
    instance_mut(&mut app, panel).state.shows = true;
    ignored(&mut app);
    assert!(
        seen(&mut app)
            .events
            .contains(&(panel, EventKind::PointerLeave, old))
    );
}

#[test]
fn invalid_declarations_and_raw_values_are_ignored_and_warn_once() {
    let mut app = app(true);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    let panel = panel(&mut app, BUTTON, OK);
    let other = app.world_mut().spawn_empty().id();
    let warnings = Log::new(|metadata| {
        metadata.target().ends_with("plugin::input") && *metadata.level() == Level::WARN
    });
    warnings.collect(|| {
        document_mut(&mut app, panel).visible = false;
        declare(&mut app, panel, 10., 10.);
        frame(&mut app);
        assert_eq!(warnings.len(), 0);
        for entity in [screen, other, screen, other] {
            declare(&mut app, entity, 10., 10.);
            frame(&mut app);
            assert!(!capture(&app).pointer);
        }
        assert_eq!(warnings.len(), 2);
        let position = Vec2::splat(10.);
        inject(&mut app, screen, UiInput::PointerMove(position));
        for _ in 0..2 {
            inject(&mut app, screen, UiInput::PointerMove(Vec2::INFINITY));
            inject(
                &mut app,
                screen,
                UiInput::Wheel {
                    position,
                    delta: UiWheel::Pixels(Vec2::NAN),
                },
            );
            frame(&mut app);
            assert!(has(&app, screen, "ok", ElementState::HOVER));
            assert!(
                !seen(&mut app)
                    .events
                    .iter()
                    .any(|e| e.1 == EventKind::Wheel)
            );
        }
        assert_eq!(warnings.len(), 3);
    });
}
