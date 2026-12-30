//! When a document shows, and what a change of its source or its visibility does.

use super::support::*;
use crate::{DomError, UiDocument, UiInstance, render::gpu::tests::inside};
use bevy::{app::App, asset::AssetServer};

#[test]
fn a_spawned_document_shows_over_the_clear_color_once_its_files_have_loaded_and_not_before() {
    let folder = Folder::new("show");
    folder.write(
        "page.css",
        format!(
            "{BASE} div {{ position: absolute; left: 4px; top: 6px; width: 20px; \
             height: 10px; background: rgb(200, 100, 50) }}"
        ),
    );
    let mut app = ui_app(&folder, 64, 48);
    // The HTML file does not exist, so its load fails and nothing shows.
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::new(source.clone()));
    assert!(instance(&app, entity).dom().document_element().is_none());
    assert!(picture(&app).wrong(|_, _| BLUE).is_empty());
    assert_eq!(passes(&app), (0, 0));
    assert!(app.world().resource::<Ready>().0.is_empty());

    folder.write("page.html", page("<div></div>"));
    app.world()
        .resource::<AssetServer>()
        .reload(source.path().unwrap().clone());
    // The stylesheet starts loading when the HTML file has loaded, so the two
    // may arrive in different frames. The document is built when both are in.
    run_until(&mut app, |world| {
        world
            .get::<UiInstance>(entity)
            .unwrap()
            .dom()
            .document_element()
            .is_some()
    });
    let image = picture(&app);
    image.assert_all(|x, y| {
        if inside(x, y, [4, 6, 24, 16]) {
            [200, 100, 50, 255]
        } else {
            BLUE
        }
    });
    assert_eq!(passes(&app), (1, 1));
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity]);
    drop(source);
}

#[test]
fn a_document_whose_html_never_loads_draws_nothing_and_holds_up_no_other() {
    let folder = Folder::new("missing");
    folder.write(
        "page.css",
        format!("{BASE} div {{ height: 8px; background: red }}"),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 16, 16);
    let missing = load(&mut app, "missing.html");
    let shown = load(&mut app, "page.html");
    let missing = show(&mut app, UiDocument::new(missing));
    show(&mut app, UiDocument::new(shown));
    let image = picture(&app);
    assert_eq!(image.at(3, 3), RED);
    assert_eq!(image.at(3, 12), BLUE);
    assert!(render(&app).texture(missing).is_none());
    assert_eq!(passes(&app), (1, 1));
}

#[test]
fn a_document_hidden_from_the_start_is_built_but_neither_drawn_nor_laid_over_until_shown() {
    let folder = Folder::new("hidden");
    folder.write(
        "page.css",
        format!("{BASE} div {{ height: 4px; background: rgb(255, 0, 0) }}"),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let entity = show(
        &mut app,
        UiDocument {
            visible: false,
            ..UiDocument::new(source)
        },
    );
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity]);
    assert!(instance(&app, entity).dom().body().is_some());
    assert_eq!(passes(&app), (0, 0));
    assert!(picture(&app).wrong(|_, _| BLUE).is_empty());

    document_mut(&mut app, entity).visible = true;
    run(&mut app);
    assert_eq!(passes(&app), (1, 1));
    assert_eq!(picture(&app).at(1, 1), RED);
}

#[test]
fn a_document_given_another_source_drops_the_old_one_and_shows_the_new_once_it_has_loaded() {
    let folder = Folder::new("swap");
    folder.write("page.css", BASE);
    folder.write(
        "red.html",
        page("<div style=\"height: 8px; background: rgb(255, 0, 0)\"></div>"),
    );
    folder.write(
        "green.html",
        page("<div style=\"height: 8px; background: rgb(0, 255, 0)\"></div>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    let red = load(&mut app, "red.html");
    let missing = load(&mut app, "missing.html");
    let green = load(&mut app, "green.html");
    let entity = show(&mut app, UiDocument::new(red));
    assert_eq!(picture(&app).at(1, 1), RED, "{:?}", passes(&app));

    let first_div = |app: &App| {
        let dom = instance(app, entity).dom();
        dom.first_child(dom.body().unwrap()).unwrap()
    };
    let red_div = first_div(&app);

    // With a source that never loads, the old document goes and nothing shows.
    document_mut(&mut app, entity).source = missing;
    run(&mut app);
    assert!(instance(&app, entity).dom().document_element().is_none());
    assert!(render(&app).texture(entity).is_none());
    assert_eq!(picture(&app).at(1, 1), BLUE, "{:?}", passes(&app));
    run(&mut app);
    assert!(render(&app).texture(entity).is_none());

    document_mut(&mut app, entity).source = green;
    run(&mut app);
    assert_eq!(picture(&app).at(1, 1), GREEN, "{:?}", passes(&app));
    // The trees have the same shape, but an id of the old one names nothing in
    // the new one.
    assert!(instance(&app, entity).dom().contains(first_div(&app)));
    assert!(!instance(&app, entity).dom().contains(red_div));
    assert_eq!(
        instance_mut(&mut app, entity)
            .dom_mut()
            .set_style_property(red_div, "background", "rgb(255, 0, 0)")
            .unwrap_err()
            .message,
        DomError::NoSuchNode.to_string()
    );
    run(&mut app);
    assert_eq!(picture(&app).at(1, 1), GREEN, "{:?}", passes(&app));
    assert_eq!(app.world().resource::<Ready>().0, [entity, entity]);
}

#[test]
fn two_instances_of_one_html_file_are_independent() {
    let folder = Folder::new("twins");
    folder.write("page.css", BASE);
    folder.write("page.html", page("<p id=\"name\">A</p>"));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let first = app.world_mut().spawn(UiDocument::new(source.clone())).id();
    let second = show(&mut app, UiDocument::new(source));
    let mut live = instance_mut(&mut app, first);
    let name = live.dom().element_by_id("name").unwrap();
    live.dom_mut().set_text_content(name, "B").unwrap();
    run(&mut app);
    let text = |app: &App, entity| {
        let live = instance(app, entity);
        live.dom()
            .text_content(live.dom().element_by_id("name").unwrap())
    };
    assert_eq!(
        (text(&app, first), text(&app, second)),
        ("B".into(), "A".into())
    );

    // An id of one document names nothing in the other, not even a node that was
    // created in the same slot.
    let created = instance_mut(&mut app, first)
        .dom_mut()
        .create_element("i")
        .unwrap();
    let mut other = instance_mut(&mut app, second);
    assert!(!other.dom().contains(name));
    assert_eq!(
        other.dom_mut().set_text_content(name, "C"),
        Err(DomError::NoSuchNode)
    );
    let twin = other.dom_mut().create_element("i").unwrap();
    assert_eq!(twin.index(), created.index());
    assert!(!other.dom().contains(created));
    assert!(!instance(&app, first).dom().contains(twin));
    run(&mut app);
    assert_eq!(
        (text(&app, first), text(&app, second)),
        ("B".into(), "A".into())
    );
}

#[test]
fn a_document_given_its_source_back_after_another_is_a_new_tree() {
    let folder = Folder::new("back");
    folder.write("page.css", BASE);
    folder.write("red.html", page("<p id=\"name\">A</p>"));
    folder.write("green.html", page("<p id=\"name\">B</p>"));
    let mut app = ui_app(&folder, 8, 8);
    let red = load(&mut app, "red.html");
    let green = load(&mut app, "green.html");
    let entity = show(&mut app, UiDocument::new(red.clone()));
    let name = |app: &App| element(app, entity, "name");
    let old = name(&app);

    document_mut(&mut app, entity).source = green;
    run(&mut app);
    document_mut(&mut app, entity).source = red;
    run(&mut app);
    let new = name(&app);
    assert_eq!(instance(&app, entity).dom().text_content(new), "A");
    assert_ne!(new, old);
    assert_eq!(
        instance_mut(&mut app, entity)
            .dom_mut()
            .set_text_content(old, "C"),
        Err(DomError::NoSuchNode)
    );
    // The next frame's `Update` reads the last message.
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity; 3]);
}
