//! The game's own text input beside the UI's.

use super::{super::support::*, CSS, active, commit, compose, ends, interrupt_unfocused, owner};
use crate::UiKeyFocus;
use bevy::{
    app::{App, Update},
    window::{PrimaryWindow, Window},
};
use bevy_ecs::prelude::*;
use glam::Vec2;

#[test]
fn a_commit_for_the_games_own_input_never_lands_in_a_field_focused_in_the_same_frame() {
    let mut app = app(true);
    let entity = spawn(&mut app, 0, CSS, "<input id=a>");
    window_focus(&mut app, true);

    app.world_mut().spawn((
        Window {
            ime_enabled: true,
            ..Default::default()
        },
        PrimaryWindow,
    ));
    frame(&mut app);
    assert_eq!(owner(&app), None);
    commit(&mut app, "game");
    click(&mut app, 4., 16.);
    assert_eq!(owner(&app), Some(entity));
    frame(&mut app);
    assert!(active(&app).is_some());
    assert_eq!(value(&app, entity, "a").as_deref(), Some(""));
}

#[test]
fn a_documents_interruption_leaves_the_games_own_input_alone() {
    let mut app = app(true);
    let menu = spawn(&mut app, 0, CSS, "<button id=ok autofocus>ok</button>");
    let field = spawn(&mut app, 0, CSS, "<input id=a>");
    window_focus(&mut app, true);
    frame(&mut app);
    assert_eq!(key_focus(&app), Some(menu));

    let former = Vec2::new(73., 29.);
    let window = app
        .world_mut()
        .spawn((
            Window {
                ime_enabled: true,
                ime_position: former,
                ..Default::default()
            },
            PrimaryWindow,
        ))
        .id();
    let game = |app: &App| {
        let w = app.world().get::<Window>(window).unwrap();
        (w.ime_enabled, w.ime_position)
    };
    interrupt_unfocused(&mut app, field);
    frames(&mut app, 3);
    assert_eq!(game(&app), (true, former));
    // The field gets the input and composes. The game takes the keys back in
    // `Update`, so the composition ends a frame later.
    let node = element(&app, field, "a");
    let mut instance = instance_mut(&mut app, field);
    assert!(instance.focus(node));
    app.world_mut().resource_mut::<UiKeyFocus>().set(field);
    frames(&mut app, 2);
    assert_eq!(owner(&app), Some(field));
    compose(&mut app);
    /// Whether the game takes the keys back in the next `Update`.
    #[derive(Resource)]
    struct Release(bool);
    app.insert_resource(Release(true)).add_systems(
        Update,
        |mut release: ResMut<Release>, mut key: ResMut<UiKeyFocus>| {
            if std::mem::take(&mut release.0) {
                key.clear();
            }
        },
    );

    {
        let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
        w.ime_enabled = false;
        w.ime_position = Vec2::ZERO;
    }
    frame(&mut app);
    assert_eq!(owner(&app), None);
    assert_eq!(game(&app), (true, former));
    frames(&mut app, 2);
    assert_eq!(ends(&mut app), 1);
}

#[test]
fn the_games_own_ime_request_comes_back_however_the_field_lets_go() {
    let own = (true, Vec2::new(31., 17.));
    for way in 0..4 {
        let mut app = app(true);
        let window = Window {
            ime_enabled: own.0,
            ime_position: own.1,
            ..Default::default()
        };
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        let settings = |app: &App| {
            let window = app.world().get::<Window>(window).unwrap();
            (window.ime_enabled, window.ime_position)
        };
        let entity = spawn(&mut app, 0, CSS, "<input id=a><input id=p type=password>");
        frames(&mut app, 2);
        assert_eq!(settings(&app), own);
        click(&mut app, 10., 10.);
        frame(&mut app);
        assert!(settings(&app).0 && settings(&app).1 != own.1);
        // A password takes no IME, whatever the game had.
        click(&mut app, 10., 40.);
        frame(&mut app);
        assert!(!settings(&app).0);
        match way {
            0 => click(&mut app, 300., 200.),
            1 => document_mut(&mut app, entity).visible = false,
            2 => {
                app.world_mut().despawn(entity);
            }
            _ => app.world_mut().resource_mut::<UiKeyFocus>().clear(),
        }
        frames(&mut app, 2);
        assert_eq!(settings(&app), own, "way {way}");
        assert_eq!(owner(&app), None);
    }
}
