//! Which document lies over which.

use super::support::*;
use crate::UiDocument;
use bevy::app::App;
use bevy_ecs::prelude::*;

#[test]
fn documents_stack_by_order_and_hiding_or_despawning_one_takes_it_away() {
    let folder = Folder::new("stack");
    folder.write(
        "page.css",
        format!("{BASE} html {{ background: transparent }}"),
    );
    folder.write(
        "red.html",
        page("<div style=\"height: 8px; background: rgb(255, 0, 0)\"></div>"),
    );
    folder.write(
        "green.html",
        page("<div style=\"height: 4px; background: rgb(0, 255, 0)\"></div>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    let red = load(&mut app, "red.html");
    let green = load(&mut app, "green.html");
    let red = app
        .world_mut()
        .spawn(UiDocument {
            order: 1,
            ..UiDocument::new(red)
        })
        .id();
    let green = show(&mut app, UiDocument::new(green));
    let rows = |app: &App| {
        let image = picture(app);
        [image.at(2, 1), image.at(2, 6)]
    };

    assert_eq!(rows(&app), [RED, RED]);

    document_mut(&mut app, green).order = 2;
    run(&mut app);
    assert_eq!(rows(&app), [GREEN, RED]);

    document_mut(&mut app, red).visible = false;
    run(&mut app);
    assert_eq!(rows(&app), [GREEN, BLUE]);
    document_mut(&mut app, red).visible = true;
    run(&mut app);
    assert_eq!(rows(&app), [GREEN, RED]);

    // Despawned, the document goes with its texture.

    app.world_mut().despawn(green);
    run(&mut app);
    assert_eq!(rows(&app), [RED, RED]);
    run(&mut app);
    assert!(render(&app).texture(green).is_none());
}

#[test]
fn documents_of_one_order_go_by_when_they_were_spawned_and_a_negative_order_lies_below() {
    let folder = Folder::new("ties");
    folder.write(
        "page.css",
        format!("{BASE} html {{ background: transparent }}"),
    );
    let colored = |height: u32, color: &str| {
        page(&format!(
            "<div style=\"height: {height}px; background: {color}\"></div>"
        ))
    };
    folder.write("red.html", colored(8, "rgb(255, 0, 0)"));
    folder.write("green.html", colored(4, "rgb(0, 255, 0)"));
    folder.write("white.html", colored(8, "rgb(255, 255, 255)"));
    let mut app = ui_app(&folder, 8, 8);
    let [red, green, white] =
        ["red.html", "green.html", "white.html"].map(|file| load(&mut app, file));
    app.world_mut().spawn(UiDocument::new(red));
    app.world_mut().spawn(UiDocument::new(green));
    show(
        &mut app,
        UiDocument {
            order: -1,
            ..UiDocument::new(white)
        },
    );
    let image = picture(&app);
    assert_eq!([image.at(2, 1), image.at(2, 6)], [GREEN, RED]);
}

/// An app with a picture of 8 by 8 px and three documents of one order, spawned in
/// one frame.
///
/// In that order they are `red.html`, 8 px high, `green.html`, 6 px, and
/// `white.html`, 4 px.
fn three_of_one_order(folder: &Folder) -> (App, [Entity; 3]) {
    folder.write(
        "page.css",
        format!("{BASE} html {{ background: transparent }}"),
    );
    for (file, height, color) in [
        ("red.html", 8, "rgb(255, 0, 0)"),
        ("green.html", 6, "rgb(0, 255, 0)"),
        ("white.html", 4, "rgb(255, 255, 255)"),
    ] {
        folder.write(
            file,
            page(&format!(
                "<div style=\"height: {height}px; background: {color}\"></div>"
            )),
        );
    }
    let mut app = ui_app(folder, 8, 8);
    let entities = ["red.html", "green.html", "white.html"].map(|file| {
        let source = load(&mut app, file);
        app.world_mut().spawn(UiDocument::new(source)).id()
    });
    run(&mut app);
    (app, entities)
}

/// The colors of rows 1, 5 and 7 of the picture.
fn rows_1_5_7(app: &App) -> [[u8; 4]; 3] {
    let image = picture(app);
    [image.at(2, 1), image.at(2, 5), image.at(2, 7)]
}

#[test]
fn three_documents_of_one_order_spawned_in_one_frame_lie_the_later_on_top() {
    let folder = Folder::new("three-ties");
    let (mut app, [red, ..]) = three_of_one_order(&folder);
    assert_eq!(rows_1_5_7(&app), [WHITE, GREEN, RED]);
    app.world_mut().despawn(red);
    run(&mut app);
    assert_eq!(rows_1_5_7(&app), [WHITE, GREEN, BLUE]);
    // Spawned last, the red document covers the two that are left.
    let source = load(&mut app, "red.html");
    show(&mut app, UiDocument::new(source));
    assert_eq!(rows_1_5_7(&app), [RED, RED, RED]);
}

#[test]
fn a_document_spawned_into_the_index_of_a_despawned_one_still_lies_on_top_of_its_order() {
    let folder = Folder::new("reused-index");
    let (mut app, [red, green, _]) = three_of_one_order(&folder);
    let source = load(&mut app, "red.html");
    // Bevy gives freed indices out again once 128 of them have piled up,
    // the last freed first: as a game that despawns many entities does,
    // free the red document's index last of 128.
    let world = app.world_mut();
    let fillers: Vec<_> = (0..128).map(|_| world.spawn_empty().id()).collect();
    for &filler in &fillers[..127] {
        world.despawn(filler);
    }
    world.despawn(red);
    world.despawn(fillers[127]);
    let again = show(&mut app, UiDocument::new(source));
    assert!(again.index_u32() < green.index_u32(), "{again} {green}");
    // Spawned last, the red document covers the two others.
    assert_eq!(rows_1_5_7(&app), [RED, RED, RED]);
}

#[test]
fn a_hundred_documents_of_one_file_are_each_drawn_once_and_laid_over_in_one_pass() {
    let folder = Folder::new("hundred");
    // Alpha 0.02 is the byte 5.
    folder.write(
        "page.css",
        format!("{BASE} html {{ background: rgba(255, 0, 0, 0.02) }}"),
    );
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 4, 4);
    let source = load(&mut app, "page.html");
    let documents: Vec<_> = (0..100)
        .map(|_| app.world_mut().spawn(UiDocument::new(source.clone())).id())
        .collect();
    run(&mut app);
    assert_eq!(passes(&app), (100, 1));
    assert!(
        documents
            .iter()
            .all(|&entity| render(&app).texture(entity).is_some())
    );
    // Each layer keeps 250 / 255 of what is under it and adds 5 / 255 red.
    let blue = (250.0f32 / 255.0).powi(100);
    let expected = [
        ((1.0 - blue) * 255.0).round() as u8,
        0,
        (blue * 255.0).round() as u8,
        255,
    ];
    let wrong = picture(&app).wrong(|_, _| expected);
    assert!(
        wrong.iter().all(|&(_, _, color)| near(color, expected)),
        "{expected:?}: {wrong:?}"
    );
    for _ in 0..3 {
        run(&mut app);
    }
    assert_eq!(passes(&app), (100, 4));
    run(&mut app);
    let mut ready = app.world().resource::<Ready>().0.clone();
    ready.sort_by_key(|entity| entity.index_u32());
    assert_eq!(ready, documents);
    drop(source);
}
