//! Changed HTML files and stylesheets. Changed images are in `images/reloading`.

use super::support::*;
use crate::{DomError, SheetSource, UiDocument, UiInstance};
use bevy::{
    app::App,
    asset::{AssetServer, Assets, LoadState},
};
use bevy_ecs::prelude::*;
use std::time::{Duration, Instant};

#[test]
fn a_reloaded_stylesheet_restyles_the_instance_and_keeps_its_changes() {
    let folder = Folder::new("css-reload");
    let sheet = |color: &str| format!("{BASE} div {{ height: 4px; background: {color} }}");
    folder.write("page.css", sheet("rgb(255, 0, 0)"));
    folder.write("page.html", page("<div></div>"));
    let mut app = AppBuilder::new(&folder, 8, 8).watch().build();
    let entity = show_page(&mut app);
    assert_eq!(picture(&app).at(1, 1), RED);

    let mut live = instance_mut(&mut app, entity);
    let body = live.dom().body().unwrap();
    let div = live.dom().first_child(body).unwrap();
    live.dom_mut()
        .set_style_property(div, "height", "6px")
        .unwrap();
    run(&mut app);
    assert_eq!(picture(&app).at(1, 5), RED);

    let css = asset::<SheetSource>(&app, "page.css");
    let version = |world: &World| {
        world
            .resource::<Assets<SheetSource>>()
            .get(&css)
            .unwrap()
            .version
    };
    let old = version(app.world());
    folder.write("page.css", sheet("rgb(0, 255, 0)"));
    run_until(&mut app, |world| version(world) != old);
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(1, 5)], [GREEN; 2]);
    assert_eq!(image.at(1, 7), BLUE);
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity], "built once");
}

#[test]
fn a_reloaded_html_file_rebuilds_the_instance_and_one_that_does_not_parse_keeps_it() {
    let folder = Folder::new("html-reload");
    folder.write("page.css", format!("{BASE} div {{ height: 4px }}"));
    folder.write("page.html", page("<div style=\"background: red\"></div>"));
    let mut app = AppBuilder::new(&folder, 8, 8).watch().build();
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::new(source.clone()));
    let mut live = instance_mut(&mut app, entity);
    let body = live.dom().body().unwrap();
    live.dom_mut().add_class(body, "changed").unwrap();
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity]);

    folder.write("page.html", page("<div style=\"background: lime\"></div>"));
    run_until(&mut app, |world| {
        !world
            .get::<UiInstance>(entity)
            .unwrap()
            .dom()
            .contains(body)
    });
    assert_eq!(picture(&app).at(1, 1), GREEN);
    let live = instance(&app, entity);
    assert!(!live.dom().has_class(live.dom().body().unwrap(), "changed"));
    // The new tree has the same shape, but an id of the old one names nothing in it.
    assert!(!live.dom().contains(body));
    assert_eq!(
        instance_mut(&mut app, entity)
            .dom_mut()
            .add_class(body, "changed"),
        Err(DomError::NoSuchNode)
    );
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity, entity]);

    // The end tag is missing, so the reload fails with an error that names the
    // file, line and column. The document stays.
    folder.write(
        "page.html",
        "<!DOCTYPE html>\n<html><head></head><body>\n<div></body></html>",
    );
    run_until(&mut app, |world| {
        world
            .resource::<AssetServer>()
            .load_state(source.id())
            .is_failed()
    });
    let LoadState::Failed(error) = app
        .world()
        .resource::<AssetServer>()
        .load_state(source.id())
    else {
        panic!()
    };
    let error = error.to_string();
    assert!(error.contains("page.html:3:"), "{error}");
    run(&mut app);
    assert_eq!(picture(&app).at(1, 1), GREEN);
    assert_eq!(app.world().resource::<Ready>().0, [entity, entity]);
    drop(source);
}

#[cfg(unix)]
#[test]
fn a_reloaded_html_file_keeps_the_old_document_live_until_its_new_sheet_has_loaded_or_failed() {
    let folder = Folder::new("held-sheet");
    folder.write("page.css", format!("{BASE} div {{ height: 8px }}"));
    folder.write("page.html", page("<div style=\"background: red\"></div>"));
    let mut app = ui_app(&folder, 16, 8);
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::new(source.clone()));
    let held = Held::new(&folder, "held.css");
    folder.write(
        "page.html",
        page_with(
            &["held.css", "page.css"],
            "<div id=\"new\" style=\"width: 4px; background: white\"></div>",
        ),
    );
    reload(&mut app, &source);
    for _ in 0..10 {
        run(&mut app);
    }
    assert_eq!(picture(&app).at(9, 1), RED);
    set_style(&mut app, entity, "background", "lime");
    resize(&mut app, 24, 8);
    run(&mut app);
    assert_eq!(picture(&app).at(20, 1), GREEN);
    assert_eq!(app.world().resource::<Ready>().0, [entity]);

    held.release();
    run_until(&mut app, |world| {
        let live = world.get::<UiInstance>(entity).unwrap();
        live.dom().element_by_id("new").is_some()
    });
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(9, 1)], [WHITE, BLUE]);
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity; 2]);
}

#[test]
fn a_reloaded_stylesheet_keeps_running_animations_and_a_reloaded_html_file_keeps_the_clock() {
    let folder = Folder::new("motion-reload");
    let sheet = |height: u32| {
        format!(
            "{BASE} @keyframes grow {{ from {{ width: 0 }} to {{ width: 1000px }} }} \
             div {{ height: {height}px; background: rgb(255, 0, 0); \
             animation: grow 10s linear }}"
        )
    };
    folder.write("page.css", sheet(4));
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::new(source.clone()));
    for _ in 0..10 {
        run(&mut app);
    }
    // The width grows by 100 px a second of the document's own time.
    let width = |app: &App| {
        let live = instance(app, entity);
        let div = live.dom().first_child(live.dom().body().unwrap()).unwrap();
        let scene = live.clock.unwrap().scene.as_secs_f32();
        (live.border_box(div).unwrap().width, scene * 100.0)
    };
    let (shown, expected) = width(&app);
    assert!(
        expected >= 16.0 && (shown - expected).abs() < 0.1,
        "{shown} {expected}"
    );

    folder.write("page.css", sheet(6));
    let css = asset::<SheetSource>(&app, "page.css");
    reload(&mut app, &css);
    assert_eq!(picture(&app).at(1, 5), RED);
    let (shown, expected) = width(&app);
    assert!((shown - expected).abs() < 0.1, "{shown} {expected}");

    let before = instance(&app, entity).clock.unwrap();
    folder.write("page.html", page("<div id=\"new\"></div>"));
    reload(&mut app, &source);
    let live = instance(&app, entity);
    assert!(live.dom().element_by_id("new").is_some());
    let after = live.clock.unwrap();
    assert!(after.scene > before.scene && after.real > before.real);
    drop(source);
}

#[test]
fn a_reloaded_imported_stylesheet_restyles_and_a_new_import_applies_once_it_has_loaded() {
    let folder = Folder::new("import-reload");
    folder.write("a.css", "@import \"b.css\"; body { margin: 0 }");
    folder.write("b.css", "div { height: 4px; background: rgb(255, 0, 0) }");
    folder.write("page.html", page_with(&["a.css"], "<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    let rows = |app: &App| {
        let image = picture(app);
        [image.at(1, 1), image.at(1, 5)]
    };
    assert_eq!(rows(&app), [RED, BLUE]);

    folder.write("b.css", "div { height: 4px; background: rgb(0, 255, 0) }");
    let b = asset::<SheetSource>(&app, "b.css");
    reload(&mut app, &b);
    assert_eq!(rows(&app), [GREEN, BLUE]);

    folder.write("c.css", "div { height: 6px }");
    folder.write(
        "a.css",
        "@import \"b.css\"; @import \"c.css\"; body { margin: 0 }",
    );
    let a = asset::<SheetSource>(&app, "a.css");
    reload(&mut app, &a);
    // `c.css` starts loading when `a.css` has been reloaded.
    for _ in 0..100 {
        if rows(&app)[1] != BLUE {
            break;
        }
        run(&mut app);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(rows(&app), [GREEN; 2]);
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity], "built once");
}

#[test]
fn with_the_watcher_an_import_and_an_image_replaced_by_a_rename_reload_and_a_deleted_page_stays() {
    let folder = Folder::new("watched");
    let sheet =
        |height: u32| format!("{BASE} div {{ height: {height}px; background: url(a.png) }}");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("page.css", "@import \"more.css\";");
    folder.write("more.css", sheet(4));
    folder.write("page.html", page("<div></div>"));
    let mut app = AppBuilder::new(&folder, 8, 8).watch().build();
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    assert_eq!(picture(&app).at(1, 1), RED);
    let until = |app: &mut App, x: u32, y: u32, color: [u8; 4]| {
        let start = Instant::now();
        while picture(app).at(x, y) != color {
            assert!(start.elapsed() < Duration::from_secs(10), "{color:?}");
            run(app);
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    // Many editors save a file this way.
    let replace = |file: &str, contents: &[u8]| {
        folder.write("saved.tmp", contents);
        std::fs::rename(folder.0.join("saved.tmp"), folder.0.join(file)).unwrap();
    };
    replace("a.png", &png_file(4, 4, GREEN));
    until(&mut app, 1, 1, GREEN);
    replace("more.css", sheet(8).as_bytes());
    until(&mut app, 1, 6, GREEN);
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity]);

    folder.remove("page.html");
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        run(&mut app);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(picture(&app).at(1, 6), GREEN);
    folder.write("page.html", page("<div style=\"background: red\"></div>"));
    until(&mut app, 1, 6, RED);
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity; 2]);
}
