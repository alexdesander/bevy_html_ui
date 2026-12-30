//! Images that come into use, go out of use, and are shared.

use super::{super::support::*, file_slots};
use crate::{
    ImageState, SheetSource, UiDocument,
    plugin::instance::update,
    render::{gpu::tests::inside, image::UiImage},
};
use bevy::app::App;

#[test]
fn an_image_that_comes_into_use_later_takes_its_place_while_the_document_stays_up() {
    let folder = Folder::new("image-later");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("b.png", png_file(4, 4, GREEN));
    let sheet = |extra: &str| {
        format!("{BASE} div {{ height: 8px; background: rgb(255, 255, 255) }} {extra}")
    };
    folder.write("page.css", sheet(".on { background-image: url(a.png) }"));
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    assert_eq!(passes(&app).0, 1);
    let mut live = instance_mut(&mut app, entity);
    let dom = live.dom_mut();
    let div = dom.first_child(dom.body().unwrap()).unwrap();
    dom.add_class(div, "on").unwrap();
    run(&mut app);
    // While it loads, the document shows without that layer.
    assert_eq!(
        images(&app, entity),
        [("a.png".into(), ImageState::Loading)]
    );
    assert_eq!(picture(&app).at(1, 1), WHITE);
    run_until_images(&mut app, entity);
    assert_eq!(picture(&app).at(1, 1), RED);

    // A reloaded sheet that names another image.
    folder.write("page.css", sheet(".on { background-image: url(b.png) }"));
    let css = asset::<SheetSource>(&app, "page.css");
    reload(&mut app, &css);
    assert_eq!(
        images(&app, entity),
        [("b.png".into(), ImageState::Loading)]
    );
    assert_eq!(picture(&app).at(1, 1), WHITE);
    run_until_images(&mut app, entity);
    assert_eq!(picture(&app).at(1, 1), GREEN);

    // Without the element, the image goes out of use.
    let mut live = instance_mut(&mut app, entity);
    live.dom_mut().remove(div);
    run(&mut app);
    assert_eq!(images(&app, entity), []);
    assert_eq!(picture(&app).at(1, 1), BLUE);
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity], "built once");
}

#[test]
fn an_img_is_waited_for_keeps_its_picture_for_a_new_src_and_is_laid_out_for_another_size() {
    let folder = Folder::new("image-element");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("b.png", png_file(6, 2, GREEN));
    folder.write("broken.png", b"not a png");
    folder.write(
        "page.css",
        format!(
            "{BASE} img {{ display: block }} p {{ margin: 0; display: none }} \
             div {{ height: 8px; background: rgb(255, 255, 255) }}"
        ),
    );
    folder.write(
        "page.html",
        page("<img src=\"a.png\"><div></div>\n<p><img alt=\"\" src=\" broken.png\"></p>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    assert_eq!(passes(&app), (0, 0), "an image is loading");
    run_until_images(&mut app, entity);
    let shows = |app: &App, width: usize, height: usize, color: [u8; 4]| {
        picture(app).assert_all(|x, y| {
            if inside(x, y, [0, 0, width as _, height as _]) {
                color
            } else if y < height as _ {
                BLUE
            } else {
                WHITE
            }
        });
    };
    shows(&app, 4, 4, RED);
    let logged = &instance(&app, entity).logged;
    assert_eq!(logged.len(), 1, "{logged:?}");
    let report = "page.html:3:21: the image \"broken.png\" is not shown: ";
    assert!(logged[0].starts_with(report), "{logged:?}");

    // The old picture shows until the one of the new `src` is in.
    let mut live = instance_mut(&mut app, entity);
    let dom = live.dom_mut();
    let img = dom.first_child(dom.body().unwrap()).unwrap();
    dom.set_attribute(img, "src", "b.png").unwrap();
    run(&mut app);
    let used = images(&app, entity);
    assert!(used.contains(&("a.png".into(), loaded(4, 4))), "{used:?}");
    assert!(
        used.contains(&("b.png".into(), ImageState::Loading)),
        "{used:?}"
    );
    shows(&app, 4, 4, RED);
    run_until_images(&mut app, entity);
    shows(&app, 6, 2, GREEN);
    let used: Vec<String> = images(&app, entity)
        .into_iter()
        .map(|image| image.0)
        .collect();
    assert_eq!(used, ["broken.png", "b.png"]);

    // The file changes: drawn again, and laid out for another size.
    let work = *instance(&app, entity).work();
    let asset = asset::<UiImage>(&app, "b.png");
    folder.write("b.png", png_file(6, 2, RED));
    reload(&mut app, &asset);
    shows(&app, 6, 2, RED);
    assert_eq!(*instance(&app, entity).work(), work);
    folder.write("b.png", png_file(2, 5, GREEN));
    reload(&mut app, &asset);
    shows(&app, 2, 5, GREEN);
    let after = *instance(&app, entity).work();
    assert_eq!((after.styled, after.boxed), (work.styled, work.boxed));
    assert!(after.laid_out > work.laid_out && after.painted == work.painted + 1);

    // One that fails shows nothing.
    let mut live = instance_mut(&mut app, entity);
    live.dom_mut()
        .set_attribute(img, "src", "none.png")
        .unwrap();
    run(&mut app);
    shows(&app, 2, 5, GREEN);
    run_until_images(&mut app, entity);
    shows(&app, 0, 0, GREEN);
    assert!(instance(&app, entity).logged[1].starts_with("page.html:1:1: "));
    run(&mut app);
    assert_eq!(app.world().resource::<Ready>().0, [entity], "built once");
}

#[test]
fn documents_that_use_one_image_file_share_its_texture() {
    let folder = Folder::new("image-shared");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("page.css", format!("{BASE} div {{ height: 4px }}"));
    folder.write(
        "page.html",
        page("<div style=\"background: url(a.png)\"></div>"),
    );
    // Other URLs of the same file.
    folder.write(
        "other.html",
        page(
            "<div></div><div style=\"background: url(./a.png?v=2)\"></div>\
             <div style=\"background: url(/a.png)\"></div>",
        ),
    );
    let mut app = ui_app(&folder, 8, 8);
    let first = show_page(&mut app);
    let source = load(&mut app, "other.html");
    let second = show(&mut app, UiDocument::new(source));
    run_until_images(&mut app, first);
    run_until_images(&mut app, second);
    assert_eq!(images(&app, second).len(), 2);
    let slot = asset::<UiImage>(&app, "a.png").id();
    assert_eq!(file_slots(&app, first), [slot]);
    assert_eq!(file_slots(&app, second), [slot; 2]);
    assert!(render(&app).has_image(slot));
    // Both are drawn again in the frame it changes.
    let drawn = passes(&app).0;
    folder.write("a.png", png_file(4, 4, GREEN));
    let asset = asset::<UiImage>(&app, "a.png");
    reload(&mut app, &asset);
    assert_eq!(passes(&app).0, drawn + 2);
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(1, 5)], [GREEN, GREEN]);
}

#[test]
fn instances_of_one_source_have_their_own_images_which_are_each_other_s_textures() {
    let folder = Folder::new("image-instances");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("b.png", png_file(4, 4, GREEN));
    folder.write("page.css", format!("{BASE} div {{ height: 4px }}"));
    folder.write(
        "page.html",
        page("<div style=\"background: url(a.png)\"></div>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let below = app.world_mut().spawn(UiDocument::new(source.clone())).id();
    let above = show(&mut app, UiDocument::new(source));
    assert_eq!(passes(&app).0, 0);
    run_until_images(&mut app, below);
    // There is one load, so they show in the same frame.
    assert_eq!(images(&app, above), [("a.png".into(), loaded(4, 4))]);
    assert_eq!(passes(&app), (2, 1));
    assert_eq!(file_slots(&app, below), file_slots(&app, above));
    let slot = file_slots(&app, below);

    set_style(&mut app, above, "background", "url(b.png)");
    // Bevy unloads a file as soon as its last handle is dropped.
    let _a = asset::<UiImage>(&app, "a.png");
    set_style(&mut app, above, "margin-top", "4px");
    run(&mut app);
    run_until_images(&mut app, above);
    assert_eq!(images(&app, below), [("a.png".into(), loaded(4, 4))]);
    assert_eq!(file_slots(&app, below), slot);
    assert_ne!(file_slots(&app, above), slot);
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(1, 5)], [RED, GREEN]);
    // Despawning one takes nothing from the other.
    app.world_mut().despawn(below);
    set_style(&mut app, above, "background", "url(a.png)");
    run(&mut app);
    assert_eq!(images(&app, above), [("a.png".into(), loaded(4, 4))]);
    let image = picture(&app);
    assert_eq!([image.at(1, 1), image.at(1, 5)], [BLUE, RED]);
}

#[test]
fn images_that_go_and_come_back_show_their_own_files_and_let_go_of_their_textures() {
    let folder = Folder::new("image-back");
    let colors = [RED, GREEN, WHITE];
    for (index, color) in colors.iter().enumerate() {
        folder.write(&format!("{index}.png"), png_file(2, 2, *color));
    }
    folder.write(
        "page.css",
        format!(
            "{BASE} i {{ position: absolute; left: 0; width: 8px; height: 4px }} \
             #i1 {{ top: 4px }} #i2 {{ top: 8px }} .on#i0 {{ background: url(0.png) }} \
             .on#i1 {{ background: url(1.png) }} .on#i2 {{ background: url(2.png) }}"
        ),
    );
    folder.write(
        "page.html",
        page(
            "<i id=\"i0\" class=\"on\"></i><i id=\"i1\" class=\"on\"></i><i id=\"i2\" class=\"on\"></i>",
        ),
    );

    let mut app = ui_app(&folder, 8, 12);
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    let mut slots = file_slots(&app, entity);
    let mut on = [true; 3];
    // The first, the last and the one between go and come back.
    for index in [1, 0, 1, 2, 2, 0, 1, 1] {
        on[index] = !on[index];
        let mut live = instance_mut(&mut app, entity);
        let element = live.dom().element_by_id(&format!("i{index}")).unwrap();
        let dom = live.dom_mut();
        if on[index] {
            dom.add_class(element, "on").unwrap();
        } else {
            dom.remove_class(element, "on").unwrap();
        }
        run(&mut app);
        run_until_images(&mut app, entity);
        let image = picture(&app);
        for (index, color) in colors.into_iter().enumerate() {
            let expected = if on[index] { color } else { BLUE };
            assert_eq!(image.at(3, index as u32 * 4 + 1), expected, "{index}");
        }
        assert_eq!(
            images(&app, entity).len(),
            on.iter().filter(|&&on| on).count()
        );
        run(&mut app);
        run(&mut app);
        let now = file_slots(&app, entity);
        for slot in slots {
            let slot_is_free = !render(&app).has_image(slot);
            assert_eq!(slot_is_free, !now.contains(&slot), "{slot:?}");
        }
        slots = now;
    }
    assert!(instance(&app, entity).logged.is_empty());
    // All go with the instance.
    app.world_mut().despawn(entity);
    for _ in 0..3 {
        run(&mut app);
    }
    for slot in slots {
        assert!(!render(&app).has_image(slot), "{slot:?}");
    }
}

#[test]
fn an_unchanged_document_with_images_is_updated_without_an_allocation() {
    let folder = Folder::new("image-idle");
    folder.write("page.css", BASE);
    let mut body = String::new();
    for index in 0..20 {
        folder.write(&format!("{index}.png"), png_file(1, 1, RED));
        body += &format!("<div style=\"height: 1px; background: url({index}.png)\"></div>");
    }
    body += "<p style=\"background: url(missing.png)\">text</p>";
    folder.write("page.html", page(&body));
    let mut app = ui_app(&folder, 8, 32);
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    let allocated = allocations_of_five_runs(&mut app, update);
    assert_eq!(allocated[2..], [0; 3], "{allocated:?}");
    assert_eq!(file_slots(&app, entity).len(), 20);
}
