//! Changed image files.

use super::super::support::*;
use crate::{Work, render::image::UiImage};
use bevy::{
    app::App,
    asset::{AssetServer, Assets},
};
use bevy_ecs::prelude::*;

#[test]
fn a_reloaded_image_is_drawn_again_without_paint_and_one_of_another_size_painted() {
    let folder = Folder::new("image-reload");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write(
        "page.css",
        format!(
            "{BASE} div {{ height: 8px; background: url(a.png) no-repeat rgb(255, 255, 255) }}"
        ),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    let corner = |app: &App| {
        let image = picture(app);
        [image.at(1, 1), image.at(5, 5)]
    };
    assert_eq!(corner(&app), [RED, WHITE], "{:?}", passes(&app));
    let drawn = passes(&app).0;
    let work = *instance(&app, entity).work();
    let asset = asset::<UiImage>(&app, "a.png");

    folder.write("a.png", png_file(4, 4, GREEN));
    reload(&mut app, &asset);
    assert_eq!(corner(&app), [GREEN, WHITE], "{:?}", passes(&app));
    assert_eq!(passes(&app).0, drawn + 1);
    assert_eq!(*instance(&app, entity).work(), work);

    folder.write("a.png", png_file(6, 6, RED));
    reload(&mut app, &asset);
    assert_eq!(corner(&app), [RED, RED], "{:?}", passes(&app));
    assert_eq!(passes(&app).0, drawn + 2);
    let painted = Work {
        painted: work.painted + 1,
        ..work
    };
    assert_eq!(*instance(&app, entity).work(), painted);

    // A file that cannot be read keeps the picture, and is not reported by
    // the document, which shows it.
    folder.write("a.png", b"not a png");
    app.world()
        .resource::<AssetServer>()
        .reload(asset.path().unwrap().clone());
    run_until(&mut app, |world| {
        let assets = world.resource::<AssetServer>();
        assets.load_state(asset.id()).is_failed()
    });
    run(&mut app);
    assert_eq!(corner(&app), [RED, RED], "{:?}", passes(&app));
    assert!(instance(&app, entity).logged.is_empty());

    // An idle document with images does nothing.
    let (drawn, _) = passes(&app);
    for _ in 0..5 {
        run(&mut app);
    }
    assert_eq!(passes(&app).0, drawn);
    assert_eq!(*instance(&app, entity).work(), painted);
}

#[test]
fn an_image_reloaded_while_its_document_is_hidden_shows_when_the_document_does() {
    let folder = Folder::new("image-hidden");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write(
        "page.css",
        format!("{BASE} div {{ height: 8px; background: url(a.png) no-repeat }}"),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    let drawn = passes(&app).0;
    document_mut(&mut app, entity).visible = false;
    let asset = asset::<UiImage>(&app, "a.png");
    for color in [GREEN, WHITE] {
        folder.write("a.png", png_file(6, 6, color));
        reload(&mut app, &asset);
    }
    assert_eq!(passes(&app).0, drawn);
    document_mut(&mut app, entity).visible = true;
    run(&mut app);
    let image = picture(&app);
    assert_eq!([image.at(5, 5), image.at(7, 7)], [WHITE, BLUE]);
    assert_eq!(passes(&app).0, drawn + 1);
}

#[test]
fn a_failed_image_shows_once_its_file_can_be_read() {
    let folder = Folder::new("image-fixed");
    folder.write("a.png", b"not a png");
    folder.write(
        "page.css",
        format!("{BASE} div {{ height: 8px; background: url(a.png) rgb(255, 255, 255) }}"),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    assert_eq!(picture(&app).at(1, 1), WHITE);
    folder.write("a.png", png_file(4, 4, GREEN));
    let asset = asset::<UiImage>(&app, "a.png");
    reload(&mut app, &asset);
    assert_eq!(picture(&app).at(1, 1), GREEN);
    assert_eq!(instance(&app, entity).logged.len(), 1);
}

#[test]
fn a_changed_image_file_shows_wherever_it_is_used() {
    let folder = Folder::new("image-watched");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write(
        "page.css",
        format!(
            "{BASE} img, p, div, b {{ display: block; position: absolute; top: 0; margin: 0 }} \
             p {{ left: 8px; width: 8px; height: 8px; background: url(a.png) }} \
             div {{ left: 16px; border: 4px solid; border-image: url(a.png) 1 }} \
             b {{ left: 24px }} b::before {{ content: \"\"; display: block; width: 8px; height: 8px; \
             background: url(a.png); overflow: hidden; border-radius: 1px; transform: rotate(90deg); opacity: 0.5 }}"
        ),
    );
    let body = "<img src=\"a.png\"><p></p><div></div><b></b>";
    folder.write("page.html", page(body));
    let mut app = AppBuilder::new(&folder, 32, 8).watch().build();
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    // The image, the background, the border image and the image of the
    // pseudo-element.
    let shown = |app: &App| {
        let image = drawn(app, entity);
        [
            image.at(1, 1),
            image.at(11, 3),
            image.at(17, 1),
            image.at(28, 4),
        ]
    };
    let half = |color: [u8; 4]| color.map(|channel| (f32::from(channel) * 0.5).round() as u8);
    let assert_shows = |app: &App, color: [u8; 4]| {
        for (found, expected) in shown(app)
            .into_iter()
            .zip([color, color, color, half(color)])
        {
            assert!(
                near(found, expected),
                "{found:?} {expected:?}: {:?}",
                passes(app)
            );
        }
    };
    assert_shows(&app, RED);
    let asset = asset::<UiImage>(&app, "a.png");
    let version = |world: &World| {
        world
            .resource::<Assets<UiImage>>()
            .get(&asset)
            .unwrap()
            .version
    };

    let (before, work) = (version(app.world()), *instance(&app, entity).work());
    folder.write("a.png", png_file(4, 4, GREEN));
    run_until(&mut app, |world| version(world) != before);
    run(&mut app);
    assert_shows(&app, GREEN);
    assert_eq!(*instance(&app, entity).work(), work, "no paint");

    let before = version(app.world());
    folder.write("a.png", png_file(6, 6, RED));
    run_until(&mut app, |world| version(world) != before);
    run(&mut app);
    assert_shows(&app, RED);
    assert!(
        near(drawn(&app, entity).at(5, 5), RED),
        "laid out for its size"
    );
    let after = *instance(&app, entity).work();
    assert_eq!((after.styled, after.boxed), (work.styled, work.boxed));
    assert!(after.laid_out > work.laid_out);
}
