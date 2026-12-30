//! Which images the UI can show, in which size and encoding.

use super::{super::support::*, image_page, set_and_run, set_texture, solid};
use crate::{ImageState, UiDocument, UiTexture, UiTextureEncoding, UiTextures};
use bevy::{
    app::App,
    asset::{Assets, RenderAssetUsages},
    image::Image,
};
use glam::UVec2;
use wgpu::{TextureFormat, TextureViewDimension};

#[test]
fn a_texture_that_is_not_registered_removed_or_of_a_wrong_kind_paints_nothing_and_is_reported_once()
{
    let folder = Folder::new("texture-fail");
    folder.write(
        "page.css",
        format!("{BASE}\n div {{ height: 4px; background: url(texture:t) }}"),
    );
    folder.write("page.html", page("<div></div>\n<img src=\"texture:gone\">"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    assert_eq!(passes(&app).0, 1);
    let shows = |app: &App, color: [u8; 4]| {
        drawn(app, entity).assert_all(|_, y| if y < 4 { color } else { CLEAR });
    };
    shows(&app, CLEAR);
    let missing = [
        "page.css:2:21: the image \"texture:t\" is not shown: no texture is registered as \"t\"",
        "page.html:3:11: the image \"texture:gone\" is not shown: no texture is registered as \"gone\"",
    ];
    let mut logged = instance(&app, entity).logged.clone();
    logged.sort();
    assert_eq!(logged, missing);

    let remove = |app: &mut App| {
        app.world_mut().resource_mut::<UiTextures>().remove("t");
        run(app);
    };
    for _ in 0..2 {
        set_and_run(&mut app, "t", solid(4, 4, RED));
        shows(&app, RED);
        remove(&mut app);
        shows(&app, CLEAR);
    }
    assert_eq!(instance(&app, entity).logged.len(), 2);
    let failed: Vec<(String, ImageState)> = ["texture:t", "texture:gone"]
        .map(|url| (url.into(), ImageState::Failed))
        .into();
    assert_eq!(images(&app, entity), failed);

    let unorm = TextureFormat::Rgba8Unorm;
    for (layers, dimension, samples, format) in [
        (1, TextureViewDimension::D2Array, 1, unorm),
        (6, TextureViewDimension::Cube, 1, unorm),
        (1, TextureViewDimension::D2, 1, TextureFormat::Depth32Float),
        (1, TextureViewDimension::D2, 4, unorm),
        (1, TextureViewDimension::D2, 1, TextureFormat::Rgba8Uint),
    ] {
        set_and_run(&mut app, "t", solid(4, 4, RED));
        shows(&app, RED);
        let mut wrong = Image::new_uninit(
            wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: layers,
            },
            wgpu::TextureDimension::D2,
            format,
            Default::default(),
        );
        wrong.texture_descriptor.sample_count = samples;
        wrong.texture_descriptor.usage =
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT;
        wrong.texture_view_descriptor = Some(wgpu::TextureViewDescriptor {
            dimension: Some(dimension),
            ..Default::default()
        });
        set_and_run(&mut app, "t", wrong);
        shows(&app, CLEAR);
        run(&mut app);
        assert_eq!(instance(&app, entity).logged.len(), 3);
        assert_eq!(images(&app, entity), failed);
    }
    assert_eq!(
        instance(&app, entity).logged[2],
        "page.css:2:21: the image \"texture:t\" is not shown: the texture registered as \"t\" is \
         an array or a cube"
    );
}

#[test]
fn an_image_the_ui_cannot_sample_is_named_by_why_and_shows_once_it_can_be() {
    let folder = image_page("texture-unfit");
    let mut main_only = solid(4, 4, RED);
    main_only.asset_usage = RenderAssetUsages::MAIN_WORLD;
    let mut unbound = solid(4, 4, RED);
    unbound.texture_descriptor.usage = wgpu::TextureUsages::COPY_DST;
    let mut deep = solid(4, 4, RED);
    deep.texture_descriptor.dimension = wgpu::TextureDimension::D3;
    deep.texture_descriptor.size.depth_or_array_layers = 2;
    deep.data = Some(RED.repeat(32));
    for (image, reason) in [
        (main_only, "only in the main world"),
        (unbound, "not sampleable with a filtering sampler"),
        (deep, "not two-dimensional"),
    ] {
        let mut app = ui_app(&folder, 4, 4);
        let handle = set_texture(&mut app, "t", image);
        let entity = show_page(&mut app);
        for _ in 0..2 {
            run(&mut app);
        }
        drawn(&app, entity).assert_all(|_, _| CLEAR);
        let logged = &instance(&app, entity).logged;
        assert_eq!(logged.len(), 1, "{logged:?}");
        assert!(logged[0].ends_with(reason), "{logged:?}");
        assert_eq!(passes(&app).0, 1);

        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(handle.id(), solid(4, 4, GREEN))
            .unwrap();
        run(&mut app);
        drawn(&app, entity).assert_all(|_, _| GREEN);
    }
}

#[test]
fn the_view_of_an_image_decides_its_size_its_level_and_its_encoding() {
    let folder = image_page("texture-view");
    let mut app = ui_app(&folder, 8, 8);
    // Level 0 is red, level 1 a gray that an sRGB view decodes.
    let mut image = solid(8, 8, RED);
    image.texture_descriptor.mip_level_count = 2;
    image.texture_descriptor.view_formats = &[TextureFormat::Rgba8UnormSrgb];
    let gray = [100, 100, 100, 255];
    image.data.as_mut().unwrap().extend(gray.repeat(16));
    image.texture_view_descriptor = Some(wgpu::TextureViewDescriptor {
        format: Some(TextureFormat::Rgba8UnormSrgb),
        base_mip_level: 1,
        ..Default::default()
    });
    set_texture(&mut app, "t", image);
    let entity = show_page(&mut app);
    assert_eq!(images(&app, entity), [("texture:t".into(), loaded(4, 4))]);
    let image = drawn(&app, entity);
    for (x, y) in [(0, 0), (3, 3), (4, 4), (7, 7)] {
        let expected = if x < 4 { gray } else { CLEAR };
        let found = image.at(x, y);
        assert!(near(found, expected), "{x} {y}: {found:?}");
    }
}

#[test]
fn a_texture_registered_by_itself_is_premultiplied_and_read_as_its_format_says() {
    use UiTextureEncoding::*;
    let folder = image_page("texture-encoding");
    let mut app = ui_app(&folder, 4, 4);
    let source = load(&mut app, "page.html");
    let handle = set_texture(&mut app, "t", solid(4, 4, [64, 0, 0, 128]));
    let entity = show(&mut app, UiDocument::new(source));
    let mut texture = UiTexture::new(handle.clone());
    assert!(texture.premultiplied);
    for (format, encoding) in [
        (TextureFormat::Rgba8UnormSrgb, Linear),
        (TextureFormat::Rgba16Float, Linear),
        (TextureFormat::Rgba8Unorm, Srgb),
    ] {
        assert_eq!(texture.encoding.resolve(format), encoding);
    }
    for (encoding, premultiplied, red) in [
        (Auto, true, 64),
        (Srgb, false, 32),
        (Linear, true, 94),
        (Linear, false, 69),
    ] {
        texture.encoding = encoding;
        texture.premultiplied = premultiplied;
        app.world_mut()
            .resource_mut::<UiTextures>()
            .set("t", texture.clone());
        run(&mut app);
        let pixel = drawn(&app, entity).at(1, 1);
        assert!(near(pixel, [red, 0, 0, 128]), "{pixel:?}");
    }
}

#[test]
fn a_texture_without_a_main_world_image_gets_its_natural_size_from_the_gpu() {
    let folder = image_page("texture-gpu-only");
    folder.write(
        "map.html",
        page("<div style=\"height:100vh;background:red\"></div>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "map.html");
    let screen = load(&mut app, "page.html");
    let panel = app
        .world_mut()
        .spawn(UiDocument::panel(source, UVec2::new(3, 5)))
        .id();
    let handle = instance(&app, panel).panel_texture().unwrap();
    assert!(!app.world().resource::<Assets<Image>>().contains(&handle));
    app.world_mut()
        .resource_mut::<UiTextures>()
        .set("t", UiTexture::new(handle));
    let entity = show(&mut app, UiDocument::new(screen));
    run(&mut app);
    assert_eq!(images(&app, entity), [("texture:t".into(), loaded(3, 5))]);
    let expected = |color| move |x, y| if x < 3 && y < 5 { color } else { CLEAR };
    drawn(&app, entity).assert_all(expected(RED));
    set_style(&mut app, panel, "background", "lime");
    app.world_mut()
        .resource_mut::<UiTextures>()
        .mark_changed("t");
    run(&mut app);
    drawn(&app, entity).assert_all(expected(GREEN));
}
