//! Which stylesheets a document loads: links, `<style>` and `@import`.

use super::support::*;
use crate::{DocumentSource, SheetSource, UiDocument};
use bevy::{
    app::App,
    asset::{AssetServer, Assets},
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

#[test]
fn links_imports_and_font_faces_with_queries_fragments_and_escapes_load_their_files() {
    let folder = Folder::new("url-forms");
    folder.create_dir("my css");
    folder.write(
        "my css/main sheet.css",
        "@import \"b%2Ecss#x\"; \
         @font-face { font-family: Ahem; src: url(\"../ahem.ttf?v=1\") } \
         body { margin: 0; font: 10px Ahem } p { margin: 0; color: rgb(255, 255, 0) }",
    );
    folder.write(
        "my css/b.css",
        "div { height: 4px; background: rgb(255, 0, 0) }",
    );
    folder.write(
        "page.html",
        page_with(
            &["my%20css/main%20sheet.css?v=2#top"],
            "<div></div><p>X</p>",
        ),
    );
    let mut app = ui_app(&folder, 16, 16);
    show_page(&mut app);
    let image = picture(&app);
    image.assert_all(|x, y| match (x, y) {
        (_, 0..4) => RED,
        (0..10, 4..14) => YELLOW,
        _ => BLUE,
    });
}

#[test]
fn a_style_element_imports_sheets_and_loads_fonts_relative_to_its_html_file() {
    let folder = Folder::new("inline");
    for dir in ["menus", "css"] {
        folder.create_dir(dir);
    }
    folder.write(
        "css/a.css",
        "div { height: 4px; background: rgb(255, 0, 0) }",
    );
    folder.write(
        "menus/page.html",
        "<!DOCTYPE html>\n<html><head><style>@import \"../css/a.css\"; \
         @font-face { font-family: Ahem; src: url(../ahem.ttf) } \
         body { margin: 0; font: 10px Ahem } p { margin: 0; color: rgb(255, 255, 0) }\
         </style></head><body><div></div><p>X</p></body></html>",
    );
    let mut app = ui_app(&folder, 16, 16);
    let source = load(&mut app, "menus/page.html");
    show(&mut app, UiDocument::new(source.clone()));
    let sheets: Vec<_> = app
        .world()
        .resource::<Assets<DocumentSource>>()
        .get(&source)
        .unwrap()
        .sheets
        .iter()
        .map(|(path, _)| path)
        .collect();
    assert_eq!(sheets, [Path::new("css/a.css")]);
    let image = picture(&app);
    image.assert_all(|x, y| match (x, y) {
        (_, 0..4) => RED,
        (0..10, 4..14) => YELLOW,
        _ => BLUE,
    });
}

#[test]
fn a_stylesheet_that_is_missing_or_outside_the_asset_folder_leaves_the_document_without_its_rules()
{
    let folder = Folder::new("bad-links");
    folder.write(
        "page.css",
        format!("{BASE} div {{ height: 4px; background: rgb(255, 0, 0) }}"),
    );
    folder.write(
        "page.html",
        page_with(
            &[
                "missing.css",
                "../outside.css",
                "https://example.com/a.css",
                "page.css",
            ],
            "<div></div>",
        ),
    );
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    show(&mut app, UiDocument::new(source.clone()));
    let assets = app.world().resource::<AssetServer>();
    let sheets: Vec<_> = app
        .world()
        .resource::<Assets<DocumentSource>>()
        .get(&source)
        .unwrap()
        .sheets
        .iter()
        .map(|(path, sheet)| {
            (
                path.to_str().unwrap(),
                assets.load_state(sheet.id()).is_failed(),
            )
        })
        .collect();
    assert_eq!(sheets, [("missing.css", true), ("page.css", false)]);
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(1, 5)], [RED, BLUE]);
}

#[test]
fn a_stylesheet_imported_by_two_sheets_is_loaded_once() {
    let folder = Folder::new("import");
    folder.create_dir("css");
    folder.write(
        "css/common.css",
        "div { height: 2px; background: rgb(255, 0, 0) }",
    );
    folder.write("css/a.css", "@import \"common.css\";");
    folder.write("css/b.css", "@import url(./common.css); div { width: 4px }");
    folder.write(
        "page.html",
        "<!DOCTYPE html>\n<html><head><link rel=\"stylesheet\" href=\"css/a.css\">\
         <link rel=\"stylesheet\" href=\"css/b.css\"><style>body { margin: 0 }</style>\
         </head><body><div></div></body></html>",
    );
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    show(&mut app, UiDocument::new(source.clone()));
    let sheets = &app
        .world()
        .resource::<Assets<DocumentSource>>()
        .get(&source)
        .unwrap()
        .sheets;
    let imports: Vec<_> = sheets
        .iter()
        .map(|(_, sheet)| {
            app.world()
                .resource::<Assets<SheetSource>>()
                .get(sheet)
                .unwrap()
                .imports[0]
                .clone()
        })
        .collect();
    assert_eq!(imports[0], imports[1]);
    assert_eq!(imports[0].0, Path::new("css/common.css"));
    let image = picture(&app);
    assert_eq!([image.at(3, 1), image.at(5, 1)], [RED, BLUE]);
}

#[test]
fn a_sheet_that_imports_thousands_of_files_is_taken_in_a_frame_of_no_great_length() {
    let folder = Folder::new("many-imports");
    // None of these files exists. Each load fails and gives no rules.
    let css: String = (0..20_000)
        .map(|i| format!("@import \"{i}.css\";"))
        .collect();
    folder.write("page.css", css);
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    // `load` waits until every import has failed.
    let start = Instant::now();
    let entity = show(&mut app, UiDocument::new(source));
    let took = start.elapsed();
    assert!(took < Duration::from_secs(3), "{took:?}");
    assert!(instance(&app, entity).encoded.is_some());
}

#[test]
fn stylesheets_that_import_each_other_are_cut_where_the_circle_closes_and_go_with_the_document() {
    let folder = Folder::new("cycle");
    folder.write(
        "a.css",
        "@import \"a.css\"; @import \"b.css\"; body { margin: 0 } div { height: 4px }",
    );
    folder.write(
        "b.css",
        "@import \"a.css\"; div { background: rgb(255, 0, 0) }",
    );
    folder.write("page.html", page_with(&["a.css"], "<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    // Both sheets apply.
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(1, 6)], [RED, BLUE]);

    // Without the document nothing holds the sheets, so Bevy unloads them.
    app.world_mut().despawn(entity);
    run_until(&mut app, |world| {
        world.resource::<Assets<SheetSource>>().is_empty()
    });
    // Their imports are forgotten with them, so the import can go the other way.
    folder.write("a.css", "body { margin: 0 } div { height: 4px }");
    folder.write("page.html", page_with(&["b.css"], "<div></div>"));
    show_page(&mut app);
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(1, 6)], [RED, BLUE]);
}

#[test]
fn a_reloaded_sheet_is_still_known_to_import_what_would_close_a_circle() {
    let folder = Folder::new("cycle-reload");
    folder.write("a.css", "@import \"b.css\"; body { margin: 0 }");
    folder.write("b.css", "div { height: 4px; background: red }");
    folder.write("page.html", page_with(&["a.css"], "<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    let sheet = |app: &App, path: &str| {
        app.world()
            .resource::<AssetServer>()
            .get_handle::<SheetSource>(path.to_owned())
            .unwrap()
    };
    // The replaced sheet goes after the new one has recorded its imports.
    let a = sheet(&app, "a.css");
    reload(&mut app, &a);
    run(&mut app);
    folder.write(
        "b.css",
        "@import \"a.css\"; div { height: 4px; background: lime }",
    );
    let b = sheet(&app, "b.css");
    reload(&mut app, &b);
    run(&mut app);
    assert_eq!(picture(&app).at(1, 1), GREEN);
    drop((a, b));
    app.world_mut().despawn(entity);
    run_until(&mut app, |world| {
        world.resource::<Assets<SheetSource>>().is_empty()
    });
}
