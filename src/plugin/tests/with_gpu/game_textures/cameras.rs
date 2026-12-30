//! Images that a camera draws into.

use super::{super::support::*, image_page};
use crate::{DocumentSource, UiDocument, UiTexture, UiTextures};
use bevy::{
    app::App,
    asset::{Assets, Handle},
    camera::{CameraOutputMode, ClearColorConfig, RenderTarget},
    core_pipeline::tonemapping::Tonemapping,
    image::Image,
    prelude::{Camera, Camera2d, Color, Msaa},
};
use bevy_ecs::prelude::*;
use glam::UVec2;

/// An app with a page that shows what a camera, cleared to red, draws into the
/// texture `t`. Returns the camera and the page too.
fn camera_texture(name: &str) -> (Folder, App, Entity, Handle<DocumentSource>) {
    let folder = image_page(name);
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let handle = target_image(&mut app, 8, 8);
    app.world_mut()
        .resource_mut::<UiTextures>()
        .set("t", UiTexture::new(handle.clone()));
    let camera = app
        .world_mut()
        .spawn((
            Camera2d,
            RenderTarget::Image(handle.into()),
            Msaa::Off,
            Tonemapping::None,
            Camera {
                clear_color: ClearColorConfig::Custom(Color::srgb(1., 0., 0.)),
                ..Default::default()
            },
        ))
        .id();
    (folder, app, camera, source)
}

#[test]
fn a_pass_before_the_documents_are_drawn_fills_the_texture_they_show_in_that_frame() {
    let (_folder, mut app, camera, source) = camera_texture("texture-pass");
    let entity = show(&mut app, UiDocument::new(source));
    drawn(&app, entity).assert_all(|_, _| RED);
    picture(&app).assert_all(|_, _| RED);
    let count = passes(&app).0;
    let uploads = render(&app).uploads;
    for (color, expected) in [
        (Color::srgb(0., 1., 0.), GREEN),
        (Color::srgb(0., 0., 1.), BLUE),
    ] {
        app.world_mut()
            .get_mut::<Camera>(camera)
            .unwrap()
            .clear_color = ClearColorConfig::Custom(color);
        run(&mut app);
        drawn(&app, entity).assert_all(|_, _| expected);
        picture(&app).assert_all(|_, _| expected);
    }
    run(&mut app);
    assert_eq!(passes(&app).0, count + 3);
    app.world_mut().get_mut::<Camera>(camera).unwrap().is_active = false;
    for _ in 0..2 {
        run(&mut app);
    }
    assert_eq!(passes(&app).0, count + 3);
    assert_eq!(render(&app).uploads, uploads);
}

#[test]
fn a_pass_after_the_documents_are_drawn_shows_in_the_next_frame_and_no_pass_draws_nothing() {
    let (_folder, mut app, camera, source) = camera_texture("texture-late-pass");
    app.world_mut().get_mut::<Camera>(camera).unwrap().is_active = false;
    let entity = show(&mut app, UiDocument::panel(source, UVec2::splat(8)));
    drawn(&app, entity).assert_all(|_, _| CLEAR);
    let mut before = CLEAR;
    for (color, expected) in [
        (Color::srgb(1., 0., 0.), RED),
        (Color::srgb(0., 1., 0.), GREEN),
    ] {
        // The camera renders a single frame.
        let mut view = app.world_mut().get_mut::<Camera>(camera).unwrap();
        view.is_active = true;
        view.clear_color = ClearColorConfig::Custom(color);
        run(&mut app);
        drawn(&app, entity).assert_all(|_, _| before);
        app.world_mut().get_mut::<Camera>(camera).unwrap().is_active = false;
        let count = passes(&app).0;
        for _ in 0..3 {
            run(&mut app);
            drawn(&app, entity).assert_all(|_, _| expected);
            assert_eq!(passes(&app).0, count + 1);
        }
        before = expected;
    }
}

#[test]
fn a_camera_that_stays_active_does_not_keep_a_reactive_app_awake() {
    let (_folder, mut app, _, source) = camera_texture("texture-reactive");
    show(&mut app, UiDocument::new(source.clone()));
    show(&mut app, UiDocument::panel(source, UVec2::splat(8)));
    for _ in 0..3 {
        run(&mut app);
    }
    let mut requests = redraw_requests(&app);
    let count = passes(&app).0;
    for _ in 0..3 {
        run(&mut app);
        assert_eq!(requests(&app), 0);
    }
    assert_eq!(passes(&app).0, count + 6);
}

#[test]
fn only_an_active_camera_that_writes_its_output_into_a_texture_redraws_its_documents() {
    let (_folder, mut app, camera, source) = camera_texture("texture-camera-output");
    let entity = show(&mut app, UiDocument::new(source));
    drawn(&app, entity).assert_all(|_, _| RED);
    let count = passes(&app).0;
    let mut view = app.world_mut().get_mut::<Camera>(camera).unwrap();
    view.output_mode = CameraOutputMode::Skip;
    app.world_mut()
        .resource_mut::<UiTextures>()
        .mark_changed("nobody");
    for _ in 0..3 {
        run(&mut app);
    }
    assert_eq!(passes(&app).0, count);

    let other = target_image(&mut app, 8, 8);
    let shown = app.world().get::<RenderTarget>(camera).unwrap().clone();
    app.world_mut()
        .entity_mut(camera)
        .insert(RenderTarget::Image(other.into()));
    let mut view = app.world_mut().get_mut::<Camera>(camera).unwrap();
    view.output_mode = CameraOutputMode::default();
    view.clear_color = ClearColorConfig::Custom(Color::srgb(0., 1., 0.));
    for _ in 0..3 {
        run(&mut app);
    }
    assert_eq!(passes(&app).0, count);
    drawn(&app, entity).assert_all(|_, _| RED);

    app.world_mut().entity_mut(camera).insert(shown);
    run(&mut app);
    assert_eq!(passes(&app).0, count + 1);
    drawn(&app, entity).assert_all(|_, _| GREEN);
}

#[test]
fn a_camera_image_of_a_new_size_is_laid_out_and_shown_in_that_frame() {
    let (_folder, mut app, camera, source) = camera_texture("texture-camera-size");
    let entity = show(&mut app, UiDocument::new(source));
    // After this frame the size on the GPU is known too.
    run(&mut app);
    let id = app
        .world()
        .get::<RenderTarget>(camera)
        .unwrap()
        .as_image()
        .unwrap()
        .id();
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .get_mut(id)
        .unwrap()
        .resize(wgpu::Extent3d {
            width: 5,
            height: 3,
            depth_or_array_layers: 1,
        });
    run(&mut app);
    assert_eq!(images(&app, entity), [("texture:t".into(), loaded(5, 3))]);
    drawn(&app, entity).assert_all(|x, y| if x < 5 && y < 3 { RED } else { CLEAR });
}
