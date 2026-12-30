//! The wheel and smooth scrolling.

use super::support::*;
use crate::UiClock;
use bevy::window::{PrimaryWindow, Window};
use glam::Vec2;

#[test]
fn the_wheel_glides_with_smooth_scrolling_on_and_jumps_with_it_off_also_in_a_paused_document() {
    let mut app = app_with(true, false);
    let document = wheeled(&mut app);
    assert_eq!(scrolled(&app, document), 120.0);

    let mut app = app_with(true, true);
    let document = wheeled(&mut app);
    app.world_mut().entity_mut(document).insert(UiClock {
        speed: 1.0,
        paused: true,
    });
    let mut offsets = vec![scrolled(&app, document)];
    frames(&mut app, 20);
    offsets.push(scrolled(&app, document));
    assert!(offsets[0] > 0.0 && offsets[0] < 120.0, "{offsets:?}");
    assert_eq!(offsets[1], 120.0);
    assert!(!instance(&app, document).is_animating());
}

#[test]
fn a_hidden_document_that_animates_glides_on_real_time_while_its_animations_wait() {
    let mut app = app_with(true, true);
    let css = "@keyframes grow { from { width: 0 } to { width: 160px } } \
               html { overflow: auto } body { margin: 0; height: 1000px } \
               #a { height: 10px; animation: grow 1600ms linear infinite }";
    let document = spawn(&mut app, 0, css, r#"<div id="a"></div>"#);
    frame(&mut app);
    move_to(&mut app, 10.0, 10.0);
    frame(&mut app);
    wheel(&mut app, -3.0);
    frame(&mut app);
    document_mut(&mut app, document).visible = false;
    frame(&mut app);
    let started = scrolled(&app, document);
    let grown = width(&app, document, "a");
    assert!(started < 120.0, "{started}");
    frames(&mut app, 20);
    assert_eq!(scrolled(&app, document), 120.0);
    assert_eq!(width(&app, document, "a"), grown);
}

#[test]
fn the_wheel_scrolls_at_the_cursor_after_losing_window_focus() {
    let mut app = app(true);
    let document = spawn(
        &mut app,
        0,
        "html { overflow: auto } body { margin: 0; height: 1000px }",
        "",
    );
    frame(&mut app);
    move_to(&mut app, 10.0, 10.0);
    frame(&mut app);
    window_focus(&mut app, false);
    frame(&mut app);
    // An inactive window still gets the wheel, without a move.
    let mut window = Window::default();
    window.set_cursor_position(Some(Vec2::splat(10.)));
    app.world_mut().spawn((window, PrimaryWindow));
    wheel(&mut app, -1.0);
    frame(&mut app);
    let instance = instance(&app, document);
    let root = instance.scroller().unwrap();
    assert_eq!(instance.scroll_offset(root), Some((0.0, 40.0)));
}
