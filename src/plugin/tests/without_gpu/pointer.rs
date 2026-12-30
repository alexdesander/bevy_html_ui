//! Moves of the pointer, which document gets them, and the cursor.

use super::support::*;
use crate::{Cursor, ElementState, EventKind, UiCapture, UiCursor, plugin::input::cursor_icon};
use bevy::{
    input::ButtonState,
    window::{CursorGrabMode, CursorIcon, CursorOptions, PrimaryWindow, SystemCursorIcon, Window},
};

#[test]
fn the_moves_of_a_frame_make_one_pointermove_at_the_last_place() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 } div { width: 200px; height: 200px }",
        r#"<div id="area"></div>"#,
    );
    frame(&mut app);
    for x in [10.0, 20.0, 30.0] {
        move_to(&mut app, x, 10.0);
    }
    frame(&mut app);
    let area = element(&app, document, "area");
    let moves: Vec<_> = seen(&mut app)
        .events
        .into_iter()
        .filter(|(_, kind, _)| *kind == EventKind::PointerMove)
        .collect();
    assert_eq!(moves, [(document, EventKind::PointerMove, area)]);
}

#[test]
fn a_press_before_the_moves_of_its_frame_comes_before_their_pointermove() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "body { margin: 0 } div { width: 200px; height: 50px }",
        r#"<div id="a"></div><div id="b"></div>"#,
    );
    frame(&mut app);
    move_to(&mut app, 10.0, 10.0);
    frame(&mut app);
    seen(&mut app);
    // Pressed over `a`, dragged onto `b` and released there.
    button(&mut app, 10.0, 10.0, ButtonState::Pressed);
    move_to(&mut app, 10.0, 60.0);
    button(&mut app, 10.0, 60.0, ButtonState::Released);
    frame(&mut app);
    let (a, b) = (element(&app, document, "a"), element(&app, document, "b"));
    let order: Vec<_> = seen(&mut app)
        .events
        .into_iter()
        .filter(|(_, kind, _)| {
            matches!(
                kind,
                EventKind::PointerDown | EventKind::PointerUp | EventKind::PointerMove
            )
        })
        .map(|(_, kind, target)| (kind, target))
        .collect();
    assert_eq!(
        order,
        [
            (EventKind::PointerDown, a),
            (EventKind::PointerUp, b),
            (EventKind::PointerMove, b)
        ]
    );
}

#[test]
fn a_drag_that_moves_and_releases_in_one_frame_moves_first() {
    let mut app = app(true);
    spawn(&mut app, 0, BUTTON, OK);
    button(&mut app, 10., 10., ButtonState::Pressed);
    frame(&mut app);
    seen(&mut app);
    move_to(&mut app, 20., 10.);
    button(&mut app, 20., 10., ButtonState::Released);
    frame(&mut app);
    let kinds: Vec<_> = seen(&mut app).events.iter().map(|e| e.1).collect();
    assert_eq!(
        kinds,
        [
            EventKind::PointerMove,
            EventKind::PointerUp,
            EventKind::Click
        ]
    );
}

#[test]
fn a_pointer_that_enters_and_leaves_in_one_frame_is_gone() {
    let mut app = app(true);
    let (top, _) = stacked(&mut app);
    frame(&mut app);
    move_to(&mut app, 60., 60.);
    leave_window(&mut app);
    frame(&mut app);
    assert!(!has(&app, top, "panel", ElementState::HOVER));
    assert!(!capture(&app).pointer);
}

#[test]
fn the_top_document_whose_hit_counts_takes_the_pointer_and_a_body_lets_it_pass() {
    let mut app = app(true);
    let (top, bottom) = stacked(&mut app);
    frame(&mut app);

    // Over the panel, which lies over the bar: the top document has it.
    move_to(&mut app, 60.0, 60.0);
    frame(&mut app);
    assert!(has(&app, top, "panel", ElementState::HOVER));
    assert!(!has(&app, bottom, "bar", ElementState::HOVER));
    let only_pointer = UiCapture {
        pointer: true,
        screen_pointer: true,
        keyboard: false,
    };
    assert_eq!(capture(&app), only_pointer);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Pointer)));

    // Over the bar alone: the top document's body lets it pass.
    move_to(&mut app, 200.0, 100.0);
    frame(&mut app);
    assert!(!has(&app, top, "panel", ElementState::HOVER));
    assert!(has(&app, bottom, "bar", ElementState::HOVER));
    assert!(capture(&app).pointer);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Move)));
    let seen_now = seen(&mut app);
    let panel = element(&app, top, "panel");
    assert!(
        seen_now
            .events
            .contains(&(top, EventKind::PointerLeave, panel))
    );
    assert!(seen_now.pointer_runs >= 2);

    // Over the two bodies alone: the game has it, with its own cursor.
    app.world_mut().resource_mut::<UiCursor>().fallback = SystemCursorIcon::Crosshair;
    move_to(&mut app, 200.0, 250.0);
    frame(&mut app);
    assert!(!has(&app, bottom, "bar", ElementState::HOVER));
    assert!(!capture(&app).pointer);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Crosshair)));
    frame(&mut app);
    assert_eq!(seen(&mut app).pointer_runs, 0);

    // Out of the window.
    move_to(&mut app, 60.0, 60.0);
    frame(&mut app);
    leave_window(&mut app);
    frame(&mut app);
    assert!(!has(&app, top, "panel", ElementState::HOVER));
    assert!(!capture(&app).pointer);
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Crosshair)));
}

#[test]
fn a_document_whose_viewport_scrolls_takes_the_pointer_everywhere() {
    let mut app = app(true);
    let (_, bottom) = stacked(&mut app);
    let scrolling = spawn(
        &mut app,
        2,
        "html { overflow: auto } body { margin: 0; height: 1000px }",
        "",
    );
    frame(&mut app);
    move_to(&mut app, 200.0, 100.0);
    frame(&mut app);
    assert!(capture(&app).pointer);
    assert!(!has(&app, bottom, "bar", ElementState::HOVER));
    // The wheel scrolls it, a line down being 40 px.
    wheel(&mut app, -1.0);
    frame(&mut app);
    let live = instance(&app, scrolling);
    let root = live.scroller().unwrap();
    assert_eq!(live.scroll_offset(root), Some((0.0, 40.0)));
    // And its `scroll` arrives after the update.
    frame(&mut app);
    let document_node = instance(&app, scrolling).dom().root();
    assert!(
        seen(&mut app)
            .events
            .contains(&(scrolling, EventKind::Scroll, document_node))
    );
}

#[test]
fn a_captured_cursor_gives_the_ui_no_pointer() {
    let mut app = app(true);
    let (top, _) = stacked(&mut app);
    frame(&mut app);
    move_to(&mut app, 60.0, 60.0);
    frame(&mut app);
    assert!(capture(&app).pointer);
    app.world_mut().spawn((
        Window::default(),
        PrimaryWindow,
        CursorOptions {
            grab_mode: CursorGrabMode::Locked,
            ..Default::default()
        },
    ));
    move_to(&mut app, 61.0, 60.0);
    button(&mut app, 61.0, 60.0, ButtonState::Pressed);
    frame(&mut app);
    assert!(!capture(&app).pointer);
    assert!(!has(&app, top, "panel", ElementState::HOVER));
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Default)));
}

#[test]
fn the_game_keeps_its_own_cursor_icon_off_the_documents_only() {
    let mut app = app(true);
    spawn(&mut app, 0, BUTTON, OK);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    frame(&mut app);
    for (x, expected) in [
        (200., SystemCursorIcon::Wait),
        (10., SystemCursorIcon::Grab),
    ] {
        move_to(&mut app, x, 10.);
        frame(&mut app);
        // As Bevy's `CursorIconPlugin` does each frame.
        app.world_mut()
            .entity_mut(window)
            .insert(CursorIcon::System(SystemCursorIcon::Wait));
        frame(&mut app);
        let icon = app.world().get::<CursorIcon>(window).unwrap();
        assert_eq!(icon.as_system(), Some(&expected));
    }
}

#[test]
fn every_cursor_keyword_maps_to_the_icon_of_its_name_and_none_hides_it() {
    let icon = |name: &str| {
        let cursor = Cursor::from_ident(name).ok().unwrap();
        cursor_icon(cursor)
    };
    assert_eq!(icon("none"), None);
    assert_eq!(icon("auto"), Some(SystemCursorIcon::Default));
    for name in [
        "default",
        "context-menu",
        "help",
        "pointer",
        "progress",
        "wait",
        "cell",
        "crosshair",
        "text",
        "vertical-text",
        "alias",
        "copy",
        "move",
        "no-drop",
        "not-allowed",
        "grab",
        "grabbing",
        "e-resize",
        "n-resize",
        "ne-resize",
        "nw-resize",
        "s-resize",
        "se-resize",
        "sw-resize",
        "w-resize",
        "ew-resize",
        "ns-resize",
        "nesw-resize",
        "nwse-resize",
        "col-resize",
        "row-resize",
        "all-scroll",
        "zoom-in",
        "zoom-out",
    ] {
        assert_eq!(
            icon(name).map(|icon| format!("{icon:?}").to_lowercase()),
            Some(name.replace('-', ""))
        );
    }
}
