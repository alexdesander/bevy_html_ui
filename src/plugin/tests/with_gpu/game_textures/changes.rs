//! Images that change, are replaced, or go.

use super::{super::support::*, image_page, set_and_run, set_texture, solid, write};
use crate::{
    UiDocument, UiTexture, UiTextures, plugin::instance::update, render::gpu::tests::inside,
};
use bevy::{app::App, asset::Assets, image::Image};
use bevy_render::{
    RenderApp, render_asset::RenderAssets, renderer::RenderQueue, texture::GpuImage,
};
use glam::UVec2;

#[test]
fn a_texture_with_other_contents_redraws_the_documents_that_show_it_and_no_others_without_paint() {
    let folder = Folder::new("texture-contents");
    folder.write("page.css", format!("{BASE} div {{ height: 4px }}"));
    for (file, style) in [
        ("shows.html", "background: url(texture:t)"),
        ("hides.html", "display: none; background: url(texture:t)"),
        ("other.html", "background: url(texture:other)"),
    ] {
        folder.write(file, page(&format!("<div style=\"{style}\"></div>")));
    }
    let mut app = ui_app(&folder, 8, 8);
    let texture = set_and_run(&mut app, "t", solid(4, 4, RED));
    set_and_run(&mut app, "other", solid(4, 4, GREEN));
    let entities = ["shows.html", "hides.html", "other.html"].map(|file| {
        let source = load(&mut app, file);
        show(&mut app, UiDocument::new(source))
    });
    run(&mut app);
    let work = |app: &App| entities.map(|entity| *instance(app, entity).work());
    let (before, (count, _)) = (work(&app), passes(&app));
    assert_eq!(drawn(&app, entities[0]).at(1, 1), RED);

    let uploads = render(&app).uploads;
    write(&mut app, &texture, GREEN);
    run(&mut app);
    assert_eq!(passes(&app).0, count + 1);
    assert_eq!(drawn(&app, entities[0]).at(1, 1), GREEN);
    assert_eq!(work(&app), before);
    assert_eq!(render(&app).uploads, uploads);

    for _ in 0..2 {
        run(&mut app);
    }
    assert_eq!(passes(&app).0, count + 1);

    write(&mut app, &texture, WHITE);
    document_mut(&mut app, entities[0]).visible = false;
    run(&mut app);
    assert_eq!(passes(&app).0, count + 1);
    document_mut(&mut app, entities[0]).visible = true;
    set_style(&mut app, entities[1], "display", "block");
    run(&mut app);
    assert_eq!(passes(&app).0, count + 3);
    for entity in &entities[..2] {
        assert_eq!(drawn(&app, *entity).at(1, 1), WHITE);
    }
}

#[test]
fn a_texture_in_turned_and_clipped_groups_shows_its_new_contents_after_many_idle_frames() {
    let folder = Folder::new("texture-groups");
    folder.write(
        "page.css",
        format!(
            "{BASE} div, section {{ width: 16px; height: 16px; opacity: 0.5 }} \
             div {{ overflow: hidden; border-radius: 8px; background: rgb(0, 0, 255) }} \
             section {{ transform: rotate(90deg); background: rgb(255, 255, 255) }} \
             img {{ display: block; width: 8px; height: 16px }}"
        ),
    );
    let body = "<div><section><img src=\"texture:t\"></section></div>";
    folder.write("page.html", page(body));
    let mut app = ui_app(&folder, 16, 16);
    let texture = set_and_run(&mut app, "t", solid(4, 4, GREEN));
    let entity = show_page(&mut app);
    let surfaces = |app: &App| render(app).groups.surfaces();
    let assert_shows = |app: &App, top: [u8; 4]| {
        let image = drawn(app, entity);
        for (at, expected) in [
            ((8, 3), top),
            ((8, 12), [64, 64, 128, 128]),
            ((0, 0), CLEAR),
            ((15, 15), CLEAR),
        ] {
            let found = image.at(at.0, at.1);
            assert!(near(found, expected), "{at:?}: {found:?}");
        }
    };
    assert_shows(&app, [0, 64, 64, 128]);
    assert_eq!(surfaces(&app), [Some((16, 16)); 2]);

    // Group textures that are not used go after 120 frames. These are in use.
    for _ in 0..2 * 120 {
        run(&mut app);
    }
    assert_eq!(surfaces(&app), [Some((16, 16)); 2]);
    let work = *instance(&app, entity).work();
    write(&mut app, &texture, RED);
    run(&mut app);
    assert_shows(&app, [64, 0, 64, 128]);
    assert_eq!(*instance(&app, entity).work(), work);
}

#[test]
fn a_texture_set_again_is_drawn_again_and_one_of_another_size_lays_the_img_out() {
    let folder = Folder::new("texture-set");
    folder.write("page.css", format!("{BASE} img {{ display: block }}"));
    folder.write("page.html", page("<img src=\"texture:t\">"));
    let mut app = ui_app(&folder, 8, 8);
    set_and_run(&mut app, "t", solid(4, 2, RED));
    let entity = show_page(&mut app);
    let red = |x, y| {
        if inside(x, y, [0, 0, 4, 2]) {
            RED
        } else {
            CLEAR
        }
    };
    drawn(&app, entity).assert_all(red);
    let work = *instance(&app, entity).work();
    let (count, _) = passes(&app);

    set_and_run(&mut app, "t", solid(4, 2, GREEN));
    assert_eq!(drawn(&app, entity).at(1, 1), GREEN);
    assert_eq!(*instance(&app, entity).work(), work);
    assert_eq!(passes(&app).0, count + 1);

    set_and_run(&mut app, "t", solid(6, 5, GREEN));
    drawn(&app, entity).assert_all(|x, y| {
        if inside(x, y, [0, 0, 6, 5]) {
            GREEN
        } else {
            CLEAR
        }
    });
    let after = *instance(&app, entity).work();
    assert!(after.laid_out > work.laid_out);
    assert_eq!(
        (after.painted, after.styled),
        (work.painted + 1, work.styled)
    );
    assert_eq!(passes(&app).0, count + 2);
    assert_eq!(images(&app, entity), [("texture:t".into(), loaded(6, 5))]);

    let (count, _) = passes(&app);
    for (index, color) in [RED, GREEN].into_iter().enumerate() {
        app.insert_resource(UiTextures::default());
        set_and_run(&mut app, "t", solid(6, 5, color));
        assert_eq!(drawn(&app, entity).at(1, 1), color);
        assert_eq!(passes(&app).0, count + 1 + index);
    }

    set_texture(&mut app, "u", solid(4, 2, RED));
    let mut live = instance_mut(&mut app, entity);
    let dom = live.dom_mut();
    let img = dom.first_child(dom.body().unwrap()).unwrap();
    dom.set_attribute(img, "src", "texture:u").unwrap();
    run(&mut app);
    drawn(&app, entity).assert_all(red);
    run(&mut app);
    assert_eq!(images(&app, entity), [("texture:u".into(), loaded(4, 2))]);
}

#[test]
fn mark_changed_refreshes_only_the_document_showing_the_written_image() {
    let folder = image_page("texture-mark");
    folder.write("other.html", page("<img src=\"texture:u\">"));
    let mut app = ui_app(&folder, 8, 8);
    let texture = set_texture(&mut app, "t", solid(4, 4, RED));
    set_texture(&mut app, "u", solid(4, 4, BLUE));
    let other = load(&mut app, "other.html");
    let entity = show_page(&mut app);
    let unchanged = show(&mut app, UiDocument::new(other));
    let count = passes(&app).0;
    let uploads = render(&app).uploads;
    let world = app.sub_app(RenderApp).world();
    let gpu = world
        .resource::<RenderAssets<GpuImage>>()
        .get(&texture)
        .unwrap();
    world.resource::<RenderQueue>().write_texture(
        gpu.texture.as_image_copy(),
        &GREEN.repeat(16),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(16),
            rows_per_image: None,
        },
        gpu.texture.size(),
    );
    run(&mut app);
    assert_eq!(passes(&app).0, count);
    drawn(&app, entity).assert_all(|x, y| if x < 4 && y < 4 { RED } else { CLEAR });
    app.world_mut()
        .resource_mut::<UiTextures>()
        .mark_changed("t");
    run(&mut app);
    assert_eq!(drawn(&app, entity).at(0, 0), GREEN);
    assert_eq!(drawn(&app, unchanged).at(0, 0), BLUE);
    run(&mut app);
    assert_eq!(passes(&app).0, count + 1);
    assert_eq!(render(&app).uploads, uploads);
}

#[test]
fn a_changed_image_redraws_the_panel_and_the_screen_document_that_show_it_in_that_frame() {
    let folder = image_page("texture-both");
    let mut app = ui_app(&folder, 4, 4);
    let source = load(&mut app, "page.html");
    let texture = set_texture(&mut app, "t", solid(4, 4, RED));
    // A second name of the same image.
    app.world_mut()
        .resource_mut::<UiTextures>()
        .set("u", UiTexture::new(texture.clone()));
    let panel = app
        .world_mut()
        .spawn(UiDocument::panel(source.clone(), UVec2::splat(4)))
        .id();
    let screen = show(&mut app, UiDocument::new(source));
    let mut live = instance_mut(&mut app, screen);
    let dom = live.dom_mut();
    let img = dom.first_child(dom.body().unwrap()).unwrap();
    dom.set_attribute(img, "src", "texture:u").unwrap();
    for _ in 0..3 {
        run(&mut app);
    }
    let count = passes(&app).0;
    write(&mut app, &texture, GREEN);
    for _ in 0..3 {
        run(&mut app);
        for entity in [panel, screen] {
            drawn(&app, entity).assert_all(|_, _| GREEN);
        }
        assert_eq!(passes(&app).0, count + 2);
    }
}

#[test]
fn a_hidden_document_releases_an_unregistered_game_image() {
    let folder = image_page("texture-release");
    let mut app = ui_app(&folder, 8, 8);
    let id = set_texture(&mut app, "t", solid(8, 8, RED)).id();
    let entity = show_page(&mut app);
    assert_eq!(picture(&app).at(0, 0), RED);
    document_mut(&mut app, entity).visible = false;
    app.world_mut().resource_mut::<UiTextures>().remove("t");
    for _ in 0..2 {
        run(&mut app);
    }
    assert!(!app.world().resource::<Assets<Image>>().contains(id));
    assert!(
        app.sub_app(RenderApp)
            .world()
            .resource::<RenderAssets<GpuImage>>()
            .get(id)
            .is_none()
    );
    document_mut(&mut app, entity).visible = true;
    run(&mut app);
    drawn(&app, entity).assert_all(|_, _| CLEAR);
}

#[test]
fn an_unchanged_document_with_game_textures_is_updated_without_an_allocation() {
    let folder = Folder::new("texture-idle");
    folder.write("page.css", BASE);
    folder.write(
        "page.html",
        page("<img src=\"texture:t\"><p style=\"background: url(texture:nobody)\">text</p>"),
    );
    let mut app = ui_app(&folder, 8, 32);
    set_and_run(&mut app, "t", solid(4, 4, RED));
    let entity = show_page(&mut app);
    let allocated = allocations_of_five_runs(&mut app, update);
    assert_eq!(allocated[2..], [0; 3], "{allocated:?}");
    assert_eq!(instance(&app, entity).game_images().count(), 1);
}
