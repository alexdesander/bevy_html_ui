//! A document shows once its images have loaded or failed.

use super::super::support::*;
use crate::{
    ImageState, SheetSource, UiDocument, UiDocumentReady, UiInstance,
    render::{gpu::tests::inside, image::UiImage},
};
use bevy_ecs::prelude::*;

#[test]
fn a_document_is_ready_before_its_images_and_first_drawn_once_they_have_loaded_or_failed() {
    let folder = Folder::new("image-show");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("broken.png", b"not a png");
    folder.write(
        "page.css",
        format!(
            "{BASE} html {{ background: rgb(255, 255, 255) }} \
             div {{ height: 8px; background: url(a.png) no-repeat }} \
             .b {{ display: none; background: url(broken.png) }}"
        ),
    );
    folder.write("page.html", page("<div></div><div class=\"b\"></div>"));
    let mut app = ui_app(&folder, 8, 8);
    // The frame that builds the instance starts loading its images.
    let entity = show_page(&mut app);
    assert!(instance(&app, entity).dom().document_element().is_some());
    assert_eq!(instance(&app, entity).content_size(), (8.0, 8.0));
    assert_eq!(passes(&app), (0, 0));
    assert!(picture(&app).wrong(|_, _| BLUE).is_empty());
    let messages = app.world().resource::<Messages<UiDocumentReady>>();
    assert_eq!(messages.len(), 1);
    let work = *instance(&app, entity).work();

    run_until_images(&mut app, entity);
    assert_eq!(
        images(&app, entity),
        [
            ("a.png".into(), loaded(4, 4)),
            ("broken.png".into(), ImageState::Failed)
        ]
    );
    assert_eq!(passes(&app), (1, 1));
    picture(&app).assert_all(|x, y| {
        if inside(x, y, [0, 0, 4, 4]) {
            RED
        } else {
            WHITE
        }
    });
    let after = *instance(&app, entity).work();
    assert_eq!(
        (after.styled, after.laid_out),
        (work.styled, work.laid_out),
        "an image lays nothing out"
    );
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity], "once");
}

#[test]
fn the_first_show_waits_for_what_the_document_uses_after_changes_made_until_then() {
    let folder = Folder::new("image-ready");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("b.png", png_file(4, 4, GREEN));
    folder.write("page.css", format!("{BASE} div {{ height: 8px }}"));
    folder.write(
        "page.html",
        page("<div style=\"background: url(a.png)\"></div>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    // While it is hidden, it is not drawn.
    let source = load(&mut app, "page.html");
    let entity = show(
        &mut app,
        UiDocument {
            visible: false,
            ..UiDocument::new(source)
        },
    );
    run_until_images(&mut app, entity);
    let _a = asset::<UiImage>(&app, "a.png");
    // It gets another image in the frame that shows it, and waits for that one.
    set_style(&mut app, entity, "background", "url(b.png)");
    document_mut(&mut app, entity).visible = true;
    run(&mut app);
    assert_eq!(
        images(&app, entity),
        [("b.png".into(), ImageState::Loading)]
    );
    assert_eq!(passes(&app), (0, 0));
    run_until_images(&mut app, entity);
    assert_eq!(passes(&app), (1, 1));
    assert_eq!(picture(&app).at(6, 6), GREEN);

    // An image that went out of use holds nothing up.
    let source = load(&mut app, "page.html");
    let other = show(&mut app, UiDocument::new(source));
    // The file is loaded already, by the other document.
    assert_eq!(images(&app, other), [("a.png".into(), loaded(4, 4))]);
    assert_eq!(passes(&app).0, 2);
    folder.write("c.png", png_file(4, 4, RED));
    folder.write(
        "late.html",
        page("<div style=\"background: url(c.png)\"></div>"),
    );
    let source = load(&mut app, "late.html");
    let late = show(&mut app, UiDocument::new(source));
    assert_eq!(passes(&app).0, 2);
    set_style(&mut app, late, "background", "rgb(255, 255, 255)");
    run(&mut app);
    assert_eq!(images(&app, late), []);
    assert_eq!(passes(&app).0, 3);
    assert_eq!(picture(&app).at(6, 6), WHITE);
}

#[test]
fn a_reloaded_html_file_keeps_the_old_picture_until_the_images_of_the_new_one_are_in() {
    let folder = Folder::new("image-reload-html");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("b.png", png_file(4, 4, GREEN));
    folder.write("page.css", format!("{BASE} div {{ height: 8px }}"));
    let body = |url: &str, text: &str| {
        page(&format!(
            "<div style=\"background: url({url})\">{text}</div>"
        ))
    };
    folder.write("page.html", body("a.png", ""));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::new(source.clone()));
    run_until_images(&mut app, entity);
    assert_eq!(picture(&app).at(1, 1), RED);
    let drawn = passes(&app).0;

    folder.write("page.html", body("b.png", ""));
    reload(&mut app, &source);
    assert_eq!(
        images(&app, entity),
        [("b.png".into(), ImageState::Loading)]
    );
    assert_eq!(passes(&app).0, drawn);
    assert_eq!(picture(&app).at(1, 1), RED, "the old picture");
    run_until_images(&mut app, entity);
    assert_eq!(passes(&app).0, drawn + 1);
    assert_eq!(picture(&app).at(1, 1), GREEN);

    // With images that are there, it shows in that frame.
    folder.write("page.html", body("b.png", "x"));
    reload(&mut app, &source);
    assert_eq!(images(&app, entity), [("b.png".into(), loaded(4, 4))]);
    assert_eq!(passes(&app).0, drawn + 2);
    // Once they are in, it shows in the new size of the picture too.
    folder.write("page.html", body("missing.png", ""));
    reload(&mut app, &source);
    assert_eq!(passes(&app).0, drawn + 2);
    resize(&mut app, 16, 8);
    run_until_images(&mut app, entity);
    assert_eq!(passes(&app).0, drawn + 3);
    assert_eq!(picture(&app).at(1, 1), BLUE);
    let texture = render(&app).texture(entity).unwrap();
    assert_eq!((texture.width(), texture.height()), (16, 8));
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity; 4]);
}

#[cfg(unix)]
#[test]
fn a_document_waits_for_the_last_of_its_images_for_as_long_as_that_takes_and_holds_up_no_other() {
    let folder = Folder::new("image-held");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write(
        "page.css",
        format!("{BASE} div {{ height: 8px }} p {{ margin: 0 }}"),
    );
    folder.write(
        "page.html",
        page("<div style=\"background: url(a.png)\"></div><p style=\"background: url(held.png)\"></p>"),
    );
    folder.write(
        "other.html",
        page("<div style=\"width: 4px; background: rgb(255, 255, 255)\"></div>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    let held = Held::new(&folder, "held.png");
    let entity = show_page(&mut app);
    // Shown over it.
    let source = load(&mut app, "other.html");
    let other = show(&mut app, UiDocument::new(source));
    run_until(&mut app, |world| {
        let instance = world.get::<UiInstance>(entity).unwrap();
        instance.images().next().unwrap().state != ImageState::Loading
    });
    for _ in 0..20 {
        run(&mut app);
    }
    let held_up = [
        ("a.png".into(), loaded(4, 4)),
        ("held.png".into(), ImageState::Loading),
    ];
    assert_eq!(images(&app, entity), held_up);
    assert!(instance(&app, entity).encoded.is_none());
    assert_eq!(passes(&app).0, 1, "the other one alone");
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(6, 1)], [WHITE, BLUE]);
    // While it waits, it is laid out in a new size. Another one that waits can be
    // hidden and despawned.
    resize(&mut app, 16, 8);
    run(&mut app);
    assert_eq!(instance(&app, entity).content_size(), (16.0, 8.0));
    let waiting = show_page(&mut app);
    document_mut(&mut app, waiting).visible = false;
    run(&mut app);
    app.world_mut().despawn(waiting);
    run(&mut app);
    let drawn = passes(&app).0;

    held.release();
    run_until_images(&mut app, entity);
    assert_eq!(passes(&app).0, drawn + 1);
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(12, 1)], [WHITE, RED]);
    let ready = [entity, other, waiting];
    assert_eq!(app.world().resource::<Ready>().0, ready);
    drop(held);
}

#[cfg(unix)]
#[test]
fn a_held_image_that_comes_into_use_later_or_goes_again_hides_nothing() {
    let folder = Folder::new("image-held-later");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("page.css", format!("{BASE} div {{ height: 8px }}"));
    folder.write(
        "page.html",
        page("<div style=\"background: url(a.png)\"></div>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    let held = Held::new(&folder, "held.png");
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    set_style(&mut app, entity, "background", "url(held.png), url(a.png)");
    for _ in 0..5 {
        run(&mut app);
        assert_eq!(picture(&app).at(1, 1), RED);
    }
    // Bevy unloads a file as soon as its last handle is dropped.
    let _a = asset::<UiImage>(&app, "a.png");
    set_style(
        &mut app,
        entity,
        "background",
        "url(held.png) rgb(0, 255, 0)",
    );
    run(&mut app);
    assert_eq!(picture(&app).at(1, 1), GREEN);
    // A new tree of the same source waits for what it uses alone.
    let source = document_mut(&mut app, entity).source.clone();
    reload(&mut app, &source);
    assert_eq!(images(&app, entity), [("a.png".into(), loaded(4, 4))]);
    assert_eq!(picture(&app).at(1, 1), RED);

    // The old picture stays for as long as the new tree waits, and goes with
    // the instance.
    folder.write(
        "page.html",
        page("<div style=\"background: url(held.png)\"></div>"),
    );
    reload(&mut app, &source);
    for _ in 0..5 {
        run(&mut app);
        assert_eq!(picture(&app).at(1, 1), RED);
    }
    // Hidden and shown again, it is still the old one.
    for (visible, color) in [(false, BLUE), (true, RED)] {
        document_mut(&mut app, entity).visible = visible;
        run(&mut app);
        assert_eq!(picture(&app).at(1, 1), color);
    }
    // Changes go to the new tree.
    set_style(&mut app, entity, "background", "rgb(255, 255, 255)");
    run(&mut app);
    assert_eq!(picture(&app).at(1, 1), WHITE);
    set_style(&mut app, entity, "background", "url(held.png)");
    run(&mut app);
    assert_eq!(picture(&app).at(1, 1), BLUE);
    held.release();
    run_until_images(&mut app, entity);
    let states = images(&app, entity);
    assert_eq!(states, [("held.png".into(), ImageState::Failed)]);
    assert_eq!(instance(&app, entity).logged.len(), 1);
    drop(held);
}

#[cfg(unix)]
#[test]
fn a_sheet_reloaded_before_the_first_show_changes_what_is_waited_for() {
    let folder = Folder::new("image-sheet-first");
    folder.write("b.png", png_file(4, 4, GREEN));
    let sheet = |url: &str| format!("{BASE} div {{ height: 8px; background: url({url}) }}");
    folder.write("page.css", sheet("held.png"));
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let held = Held::new(&folder, "held.png");
    let entity = show_page(&mut app);
    let css = asset::<SheetSource>(&app, "page.css");
    folder.write("page.css", sheet("b.png"));
    reload(&mut app, &css);
    let waits = [("b.png".into(), ImageState::Loading)];
    assert_eq!(images(&app, entity), waits);
    assert_eq!(passes(&app).0, 0);
    run_until_images(&mut app, entity);
    assert_eq!(passes(&app).0, 1);
    assert_eq!(picture(&app).at(1, 1), GREEN);
    assert_eq!(app.world().resource::<Ready>().0, [entity]);
    drop(held);
}
