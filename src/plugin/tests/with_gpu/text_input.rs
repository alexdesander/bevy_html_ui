//! Text input and the window's input method.

use super::support::*;
use bevy::{
    app::App,
    window::{Ime, PrimaryWindow, Window},
};
use bevy_ecs::prelude::*;
use glam::Vec2;

#[test]
fn the_ui_plugin_applies_autofocus_and_delivers_window_input() {
    let folder = Folder::new("ime");
    folder.write("page.css", BASE);
    folder.write("page.html", page("<input id=a autofocus>"));
    let mut app = ui_app(&folder, 256, 128);
    let entity = show_page(&mut app);
    run_until_shown(&mut app, entity);
    run(&mut app);
    send(
        &mut app,
        Ime::Commit {
            window: Entity::PLACEHOLDER,
            value: "abc".into(),
        },
    );
    run(&mut app);
    let dom = instance(&app, entity).dom();
    assert_eq!(
        dom.value(dom.element_by_id("a").unwrap()).as_deref(),
        Some("abc")
    );
}

#[test]
fn the_window_ime_follows_the_caret_after_widgets_and_restores_both_values() {
    let folder = Folder::new("ime-widgets");
    folder.write(
        "page.css",
        format!("{BASE}input{{margin:7px;border:0;padding:0;font:10px Ahem}}"),
    );
    folder.write("page.html", page("<input id=a autofocus>"));
    let mut app = ui_app(&folder, 256, 128);
    let former = Vec2::new(73., 53.);
    let window = app
        .world_mut()
        .spawn((
            PrimaryWindow,
            Window {
                ime_position: former,
                ..Default::default()
            },
        ))
        .id();
    let entity = show_page(&mut app);
    run_until_shown(&mut app, entity);
    run(&mut app);
    let settings = |app: &App| {
        let window = app.world().get::<Window>(window).unwrap();
        (window.ime_enabled, window.ime_position)
    };
    let start = settings(&app);
    assert!(start.0);
    assert_eq!(start.1.x, 7.);
    let value = "xy".into();
    send(&mut app, Ime::Commit { window, value });
    for _ in 0..3 {
        let mut win = app.world_mut().get_mut::<Window>(window).unwrap();
        win.ime_enabled = false;
        win.ime_position = Vec2::ZERO;
        run(&mut app);
        assert_eq!(settings(&app), (true, start.1 + Vec2::X * 20.));
    }
    instance_mut(&mut app, entity).blur();
    run(&mut app);
    assert_eq!(settings(&app), (false, former));
}
