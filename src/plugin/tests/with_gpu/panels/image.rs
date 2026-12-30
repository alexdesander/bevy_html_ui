//! The image of a panel: its size, its life, and what it keeps showing.

use super::{super::support::*, panel};
use crate::{DocumentSource, UiDocument, limits::MAX_PANEL_SIZE};
use bevy::{
    app::App,
    asset::{AssetId, Assets},
    image::Image,
};
use bevy_render::{RenderApp, render_asset::RenderAssets, texture::GpuImage};
use glam::UVec2;

#[test]
fn a_panel_follows_its_own_size_and_scale_and_only_draws_and_resolves_changes() {
    let folder = Folder::new("panel-size");
    folder.write(
        "page.css",
        "body { margin: 0 } div { height: 3px; background: red }",
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let document = UiDocument::panel(source, UVec2::new(32, 16));
    assert_eq!(document.scale_factor(2.5), 1.0);
    let entity = app.world_mut().spawn(document).id();
    assert!(app.world().get::<UiDocument>(entity).unwrap().is_panel());
    let at_spawn = instance(&app, entity).panel_texture().unwrap();
    assert!(!app.world().resource::<Assets<Image>>().contains(&at_spawn));
    run(&mut app);
    assert!(app.world().get::<UiDocument>(entity).unwrap().is_panel());
    assert_eq!(instance(&app, entity).panel_texture(), Some(at_spawn));
    let first = instance(&app, entity).panel_texture().unwrap();

    assert_eq!(instance(&app, entity).viewport().width, 32.0);
    assert_eq!(drawn(&app, entity).at(0, 3), CLEAR);
    assert_eq!(passes(&app), (1, 0));
    picture(&app).assert_all(|_, _| BLUE);

    resize(&mut app, 40, 20);
    run(&mut app);
    assert_eq!(passes(&app), (1, 0));
    assert!(instance(&app, entity).panel_texture().unwrap() == first);

    assert_eq!(instance(&app, entity).viewport().width, 32.0);

    document_mut(&mut app, entity).scale = Some(2.0);
    run(&mut app);
    let scaled = instance(&app, entity).panel_texture().unwrap();
    assert!(scaled != first);
    assert_eq!(instance(&app, entity).viewport().width, 16.0);
    assert_eq!(drawn(&app, entity).at(0, 3), RED);

    document_mut(&mut app, entity).size = Some(UVec2::new(37, 23));
    run(&mut app);
    let resized = instance(&app, entity).panel_texture().unwrap();
    assert!(resized != scaled);
    assert_eq!(
        (panel(&app, entity).width(), panel(&app, entity).height()),
        (37, 23)
    );
    assert_eq!(instance(&app, entity).viewport().height, 11.5);
    assert_eq!(passes(&app), (3, 0));

    document_mut(&mut app, entity).size = Some(UVec2::new(u32::MAX, 0));
    run(&mut app);
    run(&mut app);
    let limit = MAX_PANEL_SIZE.min(render(&app).gpu.device.limits().max_texture_dimension_2d);
    let clamped = panel(&app, entity);
    assert_eq!((clamped.width(), clamped.height()), (limit, 1));
    assert_eq!(instance(&app, entity).logged.len(), 1);
    assert_eq!(passes(&app), (4, 0));

    document_mut(&mut app, entity).size = None;
    run(&mut app);
    assert!(!app.world().get::<UiDocument>(entity).unwrap().is_panel());
    assert!(instance(&app, entity).panel_texture().is_none());
    assert_eq!(passes(&app), (5, 1));
}

#[test]
fn a_panel_resized_twice_before_a_frame_draws_once_and_leaves_no_image_behind() {
    let folder = Folder::new("panel-resizes");
    folder.write("page.css", "html {background:red}");
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::panel(source, UVec2::splat(8)));
    let count = |app: &App| {
        let world = app.sub_app(RenderApp).world();
        world.resource::<RenderAssets<GpuImage>>().iter().count()
    };
    for _ in 0..2 {
        run(&mut app);
    }
    let (before, first) = (count(&app), instance(&app, entity).panel_texture());
    // It has its old size again before the frame, so it keeps the image.
    document_mut(&mut app, entity).size = Some(UVec2::splat(20));
    document_mut(&mut app, entity).size = Some(UVec2::splat(8));
    run(&mut app);
    assert_eq!(instance(&app, entity).panel_texture(), first);
    assert_eq!(passes(&app).0, 1);
    drop(first);
    for size in 9..15 {
        document_mut(&mut app, entity).size = Some(UVec2::splat(size));
        run(&mut app);
        let texture = panel(&app, entity);
        assert_eq!(texture.width(), size);
        read(&app, texture).assert_all(|_, _| RED);
    }
    assert_eq!(passes(&app).0, 7);
    for _ in 0..2 {
        run(&mut app);
    }
    assert_eq!(count(&app), before);
}

#[test]
fn a_panel_image_lives_until_the_last_handle_is_dropped() {
    let folder = Folder::new("panel-drop");
    folder.write("page.css", "html {background:red}");
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::panel(source, UVec2::splat(8)));
    let handle = instance(&app, entity).panel_texture().unwrap();
    let id = handle.id();
    let has = |app: &App, id: AssetId<Image>| {
        app.sub_app(RenderApp)
            .world()
            .resource::<RenderAssets<GpuImage>>()
            .get(id)
            .is_some()
    };
    document_mut(&mut app, entity).size = Some(UVec2::splat(16));
    run(&mut app);
    let resized = instance(&app, entity).panel_texture().unwrap().id();
    assert_ne!(id, resized);
    app.world_mut().despawn(entity);
    run(&mut app);
    assert!(has(&app, id));
    assert!(!has(&app, resized));
    drop(handle);
    run(&mut app);
    assert!(!has(&app, id));
}

#[test]
fn a_panel_keeps_its_picture_while_hidden_and_until_the_reloaded_tree_shows() {
    let folder = Folder::new("panel-reload");
    folder.write(
        "page.css",
        "body { margin: 0 } div { height: 8px; background: red }",
    );
    folder.write("page.html", page("<div></div>"));
    folder.write("a.png", png_file(4, 4, GREEN));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let mut document = UiDocument::panel(source.clone(), UVec2::splat(8));
    document.visible = false;
    let entity = show(&mut app, document);
    assert_eq!(passes(&app), (0, 0));
    read(&app, panel(&app, entity)).assert_all(|_, _| CLEAR);
    document_mut(&mut app, entity).visible = true;
    run(&mut app);
    let first = instance(&app, entity).panel_texture().unwrap();

    let pixel = |app: &App| read(app, panel(app, entity)).at(0, 0);
    assert_eq!(pixel(&app), RED);

    folder.write(
        "page.html",
        page(r#"<div style="background: url(a.png)"></div>"#),
    );
    reload(&mut app, &source);
    assert_eq!(passes(&app), (1, 0));
    assert_eq!(pixel(&app), RED);

    run_until_images(&mut app, entity);
    assert_eq!(passes(&app), (2, 0));
    assert!(instance(&app, entity).panel_texture().unwrap() == first);
    assert_eq!(pixel(&app), GREEN);

    document_mut(&mut app, entity).visible = false;
    document_mut(&mut app, entity).size = Some(UVec2::new(12, 8));
    set_style(&mut app, entity, "background", "white");
    run(&mut app);
    assert_eq!(instance(&app, entity).viewport().width, 12.0);
    assert_eq!(passes(&app), (2, 0));
    assert!(instance(&app, entity).panel_texture().unwrap() == first);
    assert_eq!(pixel(&app), GREEN);
    document_mut(&mut app, entity).visible = true;
    run(&mut app);
    assert_eq!(pixel(&app), WHITE);
    assert_eq!(panel(&app, entity).width(), 12);
}

#[cfg(unix)]
#[test]
fn a_panel_given_another_document_keeps_its_image_and_picture_until_the_new_one_shows() {
    let folder = Folder::new("panel-source");
    folder.write("page.css", "body {margin:0} div {height:100vh}");
    folder.write("page.html", page("<div style=\"background: red\"></div>"));
    folder.write(
        "next.html",
        "<!DOCTYPE html>\n<html><head><link rel=\"stylesheet\" href=\"held.css\"></head>\
         <body style=\"margin: 0; height: 100vh; background: lime\"></body></html>",
    );
    let held = Held::new(&folder, "held.css");
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::panel(source, UVec2::splat(8)));
    let texture = instance(&app, entity).panel_texture();
    let next = asset::<DocumentSource>(&app, "next.html");
    // Replacing the component runs its hooks.
    app.world_mut()
        .entity_mut(entity)
        .insert(UiDocument::panel(next.clone(), UVec2::splat(8)));
    run_until(&mut app, |world| {
        world.resource::<Assets<DocumentSource>>().contains(&next)
    });
    for _ in 0..3 {
        run(&mut app);
        assert_eq!(instance(&app, entity).panel_texture(), texture);
        read(&app, panel(&app, entity)).assert_all(|_, _| RED);
    }
    held.release();
    load(&mut app, "next.html");
    run(&mut app);
    assert_eq!(instance(&app, entity).panel_texture(), texture);
    read(&app, panel(&app, entity)).assert_all(|_, _| GREEN);

    app.world_mut().entity_mut(entity).remove::<UiDocument>();
    assert!(instance(&app, entity).panel_texture().is_none());
    app.world_mut()
        .entity_mut(entity)
        .insert(UiDocument::panel(next, UVec2::splat(8)));
    let new = instance(&app, entity).panel_texture();
    assert!(new.is_some() && new != texture);
    for _ in 0..2 {
        run(&mut app);
        assert_eq!(instance(&app, entity).panel_texture(), new);
        read(&app, panel(&app, entity)).assert_all(|_, _| GREEN);
    }
}

#[test]
fn a_document_of_one_size_and_scale_draws_whole_as_a_panel_and_again_on_the_screen() {
    let folder = Folder::new("panel-turn");
    folder.write(
        "page.css",
        format!("{BASE} div {{ height: 4px; background: red }}"),
    );
    folder.write("page.html", page("<div></div><p>X</p>"));
    let mut app = ui_app(&folder, 8, 24);
    let entity = show_page(&mut app);
    let expected = drawn(&app, entity);
    assert_eq!(picture(&app).at(1, 1), RED);
    for _ in 0..2 {
        document_mut(&mut app, entity).size = Some(UVec2::new(8, 24));
        run(&mut app);
        picture(&app).assert_all(|_, _| BLUE);
        assert!(drawn(&app, entity) == expected);
        assert_eq!(read(&app, panel(&app, entity)).at(1, 1), RED);
        document_mut(&mut app, entity).size = None;
        run(&mut app);
        assert!(instance(&app, entity).panel_texture().is_none());
        assert!(drawn(&app, entity) == expected);
        assert_eq!(picture(&app).at(1, 1), RED);
    }
    assert_eq!(passes(&app).0, 5);
}
