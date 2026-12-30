//! Images that reach the GPU late, from files or after a lost device.

use super::{super::support::*, image_page, set_and_run, set_texture, solid, write};
use crate::{UiDocument, UiTexture, UiTextures, render::image::UiImage};
use bevy::{
    app::App,
    asset::{
        Assets, RenderAssetUsages,
        meta::{AssetAction, AssetMeta, AssetMetaDyn},
    },
    image::{Image, ImageLoader},
};
use bevy_reflect::TypePath;
use bevy_render::{
    RenderApp,
    render_asset::{RenderAssetBytesPerFrame, RenderAssets},
    texture::GpuImage,
};
use glam::UVec2;

#[test]
fn an_image_missing_on_the_gpu_holds_up_no_document_and_shows_once_it_arrives() {
    let folder = Folder::new("texture-missing");
    folder.write(
        "page.css",
        "body {margin:0} img, div {display:block; height:4px}",
    );
    folder.write("page.html", page("<img src=\"texture:t\"><div></div>"));
    folder.write("over.html", page(""));
    let mut app = ui_app(&folder, 4, 8);
    let id = set_and_run(&mut app, "t", solid(4, 4, RED)).id();
    let assets = |app: &mut App| {
        app.sub_app_mut(RenderApp)
            .world_mut()
            .remove_resource::<RenderAssets<GpuImage>>()
            .unwrap()
    };
    let mut images = assets(&mut app);
    let image = images.remove(id).unwrap();
    app.sub_app_mut(RenderApp).insert_resource(images);

    let over = load(&mut app, "over.html");
    let entity = show_page(&mut app);
    show(&mut app, UiDocument::new(over));
    picture(&app).assert_all(|_, _| BLUE);
    let mut live = instance_mut(&mut app, entity);
    let dom = live.dom_mut();
    let div = dom.last_child(dom.body().unwrap()).unwrap();
    dom.set_style_property(div, "background", "lime").unwrap();
    run(&mut app);
    picture(&app).assert_all(|_, y| if y < 4 { BLUE } else { GREEN });

    let count = passes(&app).0;
    let mut images = assets(&mut app);
    images.insert(id, image);
    app.sub_app_mut(RenderApp).insert_resource(images);
    for _ in 0..2 {
        run(&mut app);
        picture(&app).assert_all(|_, y| if y < 4 { RED } else { GREEN });
        assert_eq!(passes(&app).0, count + 1);
    }
}

#[test]
fn images_that_bevys_byte_budget_uploads_late_are_drawn_as_they_arrive() {
    let folder = Folder::new("texture-budget");
    folder.write("page.css", "body {margin:0} img {display:block}");
    folder.write(
        "page.html",
        page("<img src=\"texture:a\"><img src=\"texture:b\">"),
    );
    let mut app = ui_app(&folder, 4, 8);
    let textures = ["a", "b"].map(|name| set_and_run(&mut app, name, solid(4, 4, RED)));
    let entity = show_page(&mut app);
    drawn(&app, entity).assert_all(|_, _| RED);
    // One of the two images takes the whole budget of a frame.
    app.insert_resource(RenderAssetBytesPerFrame::new(1));
    for color in [GREEN, WHITE] {
        for texture in &textures {
            write(&mut app, texture, color);
        }
        let count = passes(&app).0;
        run(&mut app);
        let image = drawn(&app, entity);
        let mut shown = [image.at(1, 1), image.at(1, 6)];
        shown.sort();
        let mut expected = [CLEAR, color];
        expected.sort();
        assert_eq!(shown, expected);
        for _ in 0..3 {
            run(&mut app);
            drawn(&app, entity).assert_all(|_, _| color);
            assert_eq!(passes(&app).0, count + 2);
        }
    }
}

#[cfg(unix)]
#[test]
fn a_game_image_file_is_waited_for_and_one_that_fails_is_reported_once_and_shows_when_repaired() {
    let folder = Folder::new("texture-file");
    folder.write("page.css", format!("{BASE} img {{ display: block }}"));
    folder.write(
        "page.html",
        page(
            "<div style=\"height: 2px; background: lime\"></div>\n\
             <img src=\"texture:t\"><img src=\"texture:t\">",
        ),
    );
    let held = Held::new(&folder, "held.png");
    let mut app = ui_app(&folder, 8, 8);
    let file = asset::<Image>(&app, "held.png");
    app.world_mut().resource_mut::<UiTextures>().set(
        "t",
        UiTexture {
            premultiplied: false,
            ..UiTexture::new(file.clone())
        },
    );
    let entity = show_page(&mut app);
    let mut redraws = redraw_requests(&app);
    for _ in 0..5 {
        run(&mut app);
        // A sleeping app would not notice that the file has arrived.
        assert!(redraws(&app) > 0);
    }
    assert_eq!(passes(&app).0, 0);
    picture(&app).assert_all(|_, _| BLUE);

    held.release();
    run_until_images(&mut app, entity);
    run(&mut app);
    assert_eq!(passes(&app).0, 1);
    drawn(&app, entity).assert_all(|_, y| if y < 2 { GREEN } else { CLEAR });
    let logged = instance(&app, entity).logged.clone();
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(
        logged[0].starts_with("page.html:3:11: the image \"texture:t\" is not shown: ")
            && logged[0].contains("held.png"),
        "{logged:?}"
    );

    drop(held);
    folder.remove("held.png");
    folder.write("held.png", png_file(4, 3, RED));
    reload(&mut app, &file);
    run(&mut app);
    assert_eq!(images(&app, entity), [("texture:t".into(), loaded(4, 3))]);
    drawn(&app, entity).assert_all(|x, y| match y {
        0..2 => GREEN,
        2..8 if x < 4 => RED,
        _ => CLEAR,
    });
    assert_eq!(passes(&app).0, 2);
    assert_eq!(instance(&app, entity).logged, logged);
}

#[test]
fn a_png_with_explicit_bevy_image_metadata_can_be_shown_as_a_game_texture() {
    let folder = Folder::new("image-meta");
    folder.write("a.png", png_file(4, 4, RED));
    let meta = AssetMeta::<ImageLoader, ()>::new(AssetAction::Load {
        loader: ImageLoader::type_path().into(),
        settings: Default::default(),
    });
    folder.write("a.png.meta", meta.serialize());
    folder.write("page.css", "body {margin:0} img {display:block}");
    folder.write("page.html", page("<img src=texture:icon>"));
    let mut app = ui_app(&folder, 8, 8);
    let image = asset(&app, "a.png");
    app.world_mut()
        .resource_mut::<UiTextures>()
        .set("icon", UiTexture::new(image));
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    assert_eq!(drawn(&app, entity).at(1, 1), RED);
}

#[test]
fn a_game_image_and_a_ui_image_can_share_a_path_but_keep_their_own_texels() {
    let folder = Folder::new("game-image");
    folder.write("a.png", png_file(4, 4, [200, 100, 50, 128]));
    let mut app = ui_app(&folder, 8, 8);
    let game = asset::<Image>(&app, "a.png");
    let ui = asset::<UiImage>(&app, "a.png");
    run_until(&mut app, |world| {
        world.resource::<Assets<Image>>().contains(&game)
            && world.resource::<Assets<UiImage>>().contains(&ui)
    });
    let game = app.world().resource::<Assets<Image>>().get(&game).unwrap();
    assert!(game.texture_descriptor.format.is_srgb());
    assert_eq!(&game.data.as_ref().unwrap()[..4], &[200, 100, 50, 128]);
    let ui = app.world().resource::<Assets<UiImage>>().get(&ui).unwrap();
    assert_eq!(ui.levels.len(), 3);
    assert_eq!(ui.levels[2], [100, 50, 25, 128]);
}

#[test]
fn a_game_image_added_while_stopped_and_a_panel_survive_recovery() {
    let folder = image_page("texture-loss");
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    set_texture(&mut app, "t", solid(8, 8, RED));
    let entity = show(&mut app, UiDocument::panel(source.clone(), UVec2::splat(8)));
    let name = instance(&app, entity).panel_texture().unwrap();
    let screen = show(&mut app, UiDocument::new(source));
    assert_eq!(picture(&app).at(0, 0), RED);
    stop_after_losses(&mut app);
    let old = lose_device(&app);
    for _ in 0..3 {
        run(&mut app);
    }
    let mut new = solid(8, 8, GREEN);
    new.asset_usage = RenderAssetUsages::RENDER_WORLD;
    set_texture(&mut app, "t", new);
    for _ in 0..3 {
        run(&mut app);
    }
    assert_eq!(old, render(&app).device_tick);
    app.world_mut().resource_mut::<Stopped>().0 = false;
    run_while(&mut app, |app| render(app).device_tick == old);
    for _ in 0..3 {
        run(&mut app);
    }
    assert_eq!(render(&app).draws, 2);
    assert_eq!(instance(&app, entity).panel_texture(), Some(name.clone()));
    let images = app
        .sub_app(RenderApp)
        .world()
        .resource::<RenderAssets<GpuImage>>();
    read(&app, &images.get(&name).unwrap().texture).assert_all(|_, _| GREEN);
    drawn(&app, screen).assert_all(|_, _| GREEN);
    picture(&app).assert_all(|_, _| GREEN);
}
