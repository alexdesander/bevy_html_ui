//! Which files the styles name, which images they become, and when those paint.

use super::*;
use crate::{
    ElementState,
    css::{LoadedSheet, MediaQueryList, SheetEntry, Stylesheet, expand_sheets},
    html,
};

#[test]
fn a_url_is_relative_to_its_sheet_to_an_imported_one_or_to_the_document() {
    let source = "<!DOCTYPE html>\n<html><head><link rel=\"stylesheet\" href=\"a/main.css\">\n\
                  <style>\n@import 'x/third.css';\n  #b { background: url(doc.png) }\n\
                  :root { --passed: url(passed.png) }</style></head>\n\
                  <body style=\"color: red; background: url(attribute.png)\">\
                  <p id=\"a\"></p><p id=\"b\"></p><p id=\"c\"></p><p id=\"d\"></p><p id=\"e\"></p></body></html>";
    let files = [
        (
            "a/main.css",
            "@import 'sub.css';\n#a { background: url(\"one.png\") }\n\
             #d { background: var(--passed) } #e { background-image: url(one.png) }",
        ),
        (
            "a/sub.css",
            "\n\n   #c { background-image: none, url(two.png) }",
        ),
        ("x/third.css", "#b { background-image: url(lost.png) }"),
    ];
    let parsed = html::parse(source).unwrap();
    let mut loader = |url: &str, importer: Option<&str>| {
        let path = match importer {
            Some(_) => format!("a/{url}"),
            None => url.to_owned(),
        };
        let (url, css) = files.iter().find(|(name, _)| *name == path)?;
        Some(LoadedSheet {
            sheet: Arc::new(Stylesheet::parse(css, Location::START).0),
            url: String::from(*url),
        })
    };
    let mut inline = |css: &str, start| Arc::new(Stylesheet::parse(css, start).0);
    let (sheets, _) = expand_sheets(&parsed.styles, &mut loader, &mut inline);
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes);
    document.set_sheets(sheets);
    assert_eq!(document.update_styles(), []);
    assert_eq!(
        names(&document),
        [
            "attribute.png",
            "a/main.css one.png",
            "doc.png",
            "a/sub.css two.png",
            "a/main.css passed.png",
        ]
    );
    let locations: Vec<Location> = document.images().map(|image| image.location).collect();
    let at = |line, column| Location { line, column };
    assert_eq!(
        locations,
        [at(7, 26), at(2, 6), at(5, 8), at(3, 9), at(3, 6)]
    );
}

#[test]
fn the_images_of_hidden_elements_count_and_those_of_states_that_are_not_set_do_not() {
    let css = "#a { display: none; background: url(a.png) } #b:hover { background: url(b.png) }";
    let mut document = painted(css, "<p id=\"a\"></p><p id=\"b\"></p>");
    assert_eq!(names(&document), ["a.png"]);
    let b = document.dom().element_by_id("b").unwrap();
    let hover = |document: &mut Document, on| {
        let dom = document.dom_mut();
        dom.set_state(b, ElementState::HOVER, on).unwrap();
        document.paint();
    };
    hover(&mut document, true);
    assert_eq!(names(&document), ["a.png", "b.png"]);
    let first = id_of(&document, "b.png");
    hover(&mut document, false);
    assert_eq!(names(&document), ["a.png"]);
    // It is another image when it comes back.
    load(&mut document, "a.png", 4, 4);
    hover(&mut document, true);
    assert_ne!(id_of(&document, "b.png"), first);
    assert_eq!(document.image(first), None);
    document.set_image(first, ImageState::Failed);
    let states: Vec<ImageState> = document.images().map(|image| image.state).collect();
    let loaded = ImageState::Loaded {
        width: 4,
        height: 4,
    };
    assert_eq!(states, [loaded, ImageState::Loading]);
}

#[test]
fn the_images_of_a_pseudo_element_count_while_it_generates_something() {
    use crate::limits::MAX_GENERATED_TEXT;
    let half = "x".repeat(MAX_GENERATED_TEXT / 2 + 1);
    let css = format!(
        "p::before {{ content: none; background: url(a.png) }} p.on::before {{ content: '' }} \
         p.long::before {{ background: none }} p::after {{ border-image: url(b.png) }} \
         p::after, p.long::before {{ content: '{half}'; display: none }}"
    );
    let mut document = painted(&css, "<p></p>");
    let body = document.dom().body().unwrap();
    let p = document.dom().first_child(body).unwrap();
    for (class, expected) in [
        ("", &["b.png"][..]),
        ("on", &["b.png", "a.png"]),
        ("", &["b.png"]),
        // The text of `::after` is past the limit then.
        ("long", &[]),
    ] {
        document.dom_mut().set_attribute(p, "class", class).unwrap();
        document.update_styles();
        assert_eq!(names(&document), expected, "{class}");
    }
}

#[test]
fn an_image_goes_with_the_last_element_that_names_it_and_keeps_its_state_until_then() {
    let css = ".a { height: 5px; background: url(a.png) }";
    let mut document = painted(css, "<p class=\"a\"></p><div><p class=\"a\"></p></div>");
    load(&mut document, "a.png", 4, 4);
    let id = id_of(&document, "a.png");
    let body = document.dom().body().unwrap();
    let first = document.dom().first_child(body).unwrap();
    document.dom_mut().remove(first);
    document.paint();
    assert_eq!(id_of(&document, "a.png"), id);
    // New sheets, and another place in the tree, name the same file.
    document.set_sheets(vec![sheet("p { color: red }"), sheet(css)]);
    document.paint();
    let div = document.dom().first_child(body).unwrap();
    let p = document.dom().first_child(div).unwrap();
    document.dom_mut().append_child(body, p).unwrap();
    document.paint();
    assert_eq!(id_of(&document, "a.png"), id);
    assert_eq!(files(&document).len(), 1);
    // Out of the tree it is not used.
    let holder = document.dom_mut().create_element("div").unwrap();
    document.dom_mut().append_child(holder, p).unwrap();
    document.paint();
    assert_eq!(names(&document), [""; 0]);
    document.dom_mut().append_child(body, p).unwrap();
    document.paint();
    assert_eq!(names(&document), ["a.png"]);
    document.set_sheets(Vec::new());
    document.paint();
    assert_eq!(names(&document), [""; 0]);
}

#[test]
fn an_image_paints_once_it_has_loaded_and_not_while_it_loads_or_when_it_failed() {
    let css = "body { margin: 0 } p { margin: 0; height: 10px; image-rendering: pixelated; \
               background: url(b.png) no-repeat, url(a.png) 2px 3px, rgb(1, 2, 3) }";
    let mut document = painted(css, "<p></p>");
    assert_eq!(files(&document), [""; 0]);
    let loaded = work(&mut document, |document| load(document, "a.png", 8, 6));
    let only_painted = Work {
        painted: 1,
        ..Work::default()
    };
    assert_eq!(loaded, only_painted);
    assert_eq!(
        files(&document),
        ["image p 0 0 100 10 tile -6 -3 8 6 spacing 0 0 repeat true true file \"a.png\" pixelated"]
    );
    // Neither shows: nothing is painted again.
    let failed = work(&mut document, |document| {
        let id = id_of(document, "b.png");
        document.set_image(id, ImageState::Failed);
    });
    assert_eq!(failed, Work::default());
    let revision = document.display_list().revision;
    let resized = work(&mut document, |document| load(document, "a.png", 16, 6));
    assert_eq!(resized, only_painted);
    assert_ne!(document.display_list().revision, revision);
    let same = work(&mut document, |document| load(document, "a.png", 16, 6));
    assert_eq!(same, Work::default());
    for (width, height) in [(0, 6), (16, 0)] {
        load(&mut document, "a.png", width, height);
        document.paint();
        assert_eq!(files(&document), [""; 0]);
    }
    // Less than 1/64 of a pixel is nothing, and gives no ratio.
    load(&mut document, "a.png", 1, 1);
    let dom = document.dom_mut();
    let body = dom.body().unwrap();
    let p = dom.first_child(body).unwrap();
    dom.set_style_property(p, "height", "2000px").unwrap();
    dom.set_style_property(p, "background-size", "cover")
        .unwrap();
    for (scale, count) in [(0.01, 0), (1.0, 1)] {
        document.set_viewport(Viewport { scale, ..VIEWPORT });
        document.paint();
        assert_eq!(files(&document).len(), count);
    }
    load(&mut document, "b.png", u32::MAX, u32::MAX);
    load(&mut document, "a.png", 1, u32::MAX);
    document.paint();
    assert_eq!(files(&document).len(), 2);
    for item in &document.display_list().items {
        if let crate::paint::Item::Image { rect, tiling, .. } = item {
            let tile = tiling.tile;
            for number in [rect.x, rect.width, tile.x, tile.y, tile.width, tile.height] {
                assert!(number.is_finite(), "{item:?}");
            }
        }
    }
}

#[test]
fn a_change_of_an_image_or_its_rendering_is_paint_damage_only() {
    let mut document = painted("p { background: url(a.png) }", "<p>x</p>");
    load(&mut document, "a.png", 8, 8);
    document.paint();
    let body = document.dom().body().unwrap();
    let p = document.dom().first_child(body).unwrap();
    for (property, value) in [
        ("background-image", "url(b.png)"),
        ("background-image", "url(b.png), url(a.png)"),
        ("image-rendering", "pixelated"),
        ("background-image", "none"),
    ] {
        let work = work(&mut document, |document| {
            let dom = document.dom_mut();
            dom.set_style_property(p, property, value).unwrap();
        });
        let expected = Work {
            styled: 1,
            painted: 1,
            ..Work::default()
        };
        assert_eq!(work, expected, "{property}: {value}");
    }
}

#[test]
fn images_past_the_limit_paint_nothing_with_one_diagnostic() {
    let body: String = (0..MAX_IMAGES + 2)
        .map(|index| format!("<p style=\"background: url({index}.png)\"></p>"))
        .collect();
    let mut document = new_document("p { height: 1px }", &body, VIEWPORT);
    let diagnostics = document.paint();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].origin, StyleOrigin::Document);
    let message = &diagnostics[0].diagnostic.message;
    assert!(message.contains("more than 4096 images"), "{message}");
    assert_eq!(document.images().count(), MAX_IMAGES);
    let ids: Vec<ImageId> = document.images().map(|image| image.id).collect();
    for id in ids {
        document.set_image(
            id,
            ImageState::Loaded {
                width: 1,
                height: 1,
            },
        );
    }
    assert_eq!(document.paint(), []);
    assert_eq!(files(&document).len(), MAX_IMAGES);
    // One that goes makes room for the next, and the notice is not given
    // again.
    let body = document.dom().body().unwrap();
    let first = document.dom().first_child(body).unwrap();
    document.dom_mut().remove(first);
    assert_eq!(document.paint(), []);
    let last = format!("{}.png", MAX_IMAGES);
    assert_eq!(names(&document).last(), Some(&last));
    assert_eq!(document.images().count(), MAX_IMAGES);
}

#[test]
fn an_image_pushed_past_the_limit_by_a_hidden_element_stops_painting() {
    let body: String = (0..MAX_IMAGES)
        .map(|index| format!("<p style=\"background: url({index}.png)\"></p>"))
        .collect();
    let css = "div { display: none } p { margin: 0; height: 1px }";
    let mut document = new_document(css, &format!("<div></div>{body}"), VIEWPORT);
    assert_eq!(document.paint(), []);
    let last = format!("{}.png", MAX_IMAGES - 1);
    load(&mut document, &last, 1, 1);
    document.paint();
    assert_eq!(files(&document).len(), 1);
    let body = document.dom().body().unwrap();
    let div = document.dom().first_child(body).unwrap();
    let dom = document.dom_mut();
    dom.set_style_property(div, "background", "url(first.png)")
        .unwrap();
    assert_eq!(document.paint().len(), 1);
    assert!(!names(&document).contains(&last));
    // What paints is in use.
    assert_eq!(files(&document), [""; 0]);
}

#[test]
fn a_sheet_under_another_url_names_other_files_also_through_variables_and_fallbacks() {
    let css = ":root { --image: url(a.png) } #a { background: var(--image) 1px 2px, red } \
               #b { background-image: var(--none, url(b.png)), url(c.png) }";
    let parsed = sheet(css);
    let under = |url: &str, media: &str| SheetEntry {
        base: ImageBase::Sheet(url.into()),
        conditions: vec![MediaQueryList::parse(media, Location::START).0],
        ..parsed.clone()
    };
    let body = "<p id=\"a\"></p><p id=\"b\"></p>";
    let mut document = new_document("", body, VIEWPORT);
    document.set_sheets(vec![
        under("x/a.css", "(max-width: 150px)"),
        under("y/b.css", "(min-width: 151px)"),
    ]);
    document.paint();
    let expected = ["x/a.css a.png", "x/a.css b.png", "x/a.css c.png"];
    assert_eq!(names(&document), expected);
    load(&mut document, "a.png", 4, 4);
    let first = id_of(&document, "a.png");
    // Only the sheet that applies counts.
    document.set_viewport(Viewport {
        width: 200.0,
        ..VIEWPORT
    });
    document.paint();
    let expected = ["y/b.css a.png", "y/b.css b.png", "y/b.css c.png"];
    assert_eq!(names(&document), expected);
    assert_eq!(document.image(first), None);
    let loading = |image: &UsedImage| image.state == ImageState::Loading;
    assert!(document.images().all(loading));
}

#[test]
fn a_variable_used_in_a_style_attribute_is_relative_to_the_document_and_an_inherited_image_to_its_sheet()
 {
    let css = ":root { --image: url(a.png) } div { background: url(b.png) } \
               .own { background: inherit; --image: url(c.png) }";
    let mut document = new_document(
        "",
        "<p style=\"background: var(--image)\"></p><div><p class=\"own\"></p></div>",
        VIEWPORT,
    );
    let entry = SheetEntry {
        base: ImageBase::Sheet("x/a.css".into()),
        ..sheet(css)
    };
    document.set_sheets(vec![entry]);
    document.paint();
    assert_eq!(names(&document), ["a.png", "x/a.css b.png"]);
    // So is one that a value set from Rust uses, and one that it holds.
    let body = document.dom().body().unwrap();
    let p = document.dom().first_child(body).unwrap();
    let dom = document.dom_mut();
    dom.set_style_property(p, "--image", "url(d.png)").unwrap();
    dom.set_style_property(p, "background-image", "url(e.png), var(--image)")
        .unwrap();
    document.paint();
    assert_eq!(names(&document), ["x/a.css b.png", "e.png", "d.png"]);
}

#[test]
fn a_sheet_set_again_keeps_its_images_and_says_where_they_are_named_now() {
    let mut document = painted("p { background: url(a.png) }", "<p></p>");
    let revision = document.images_revision();
    load(&mut document, "a.png", 4, 4);
    document.paint();
    let before = document.images().next().unwrap().clone();
    assert_eq!(before.location, Location { line: 1, column: 5 });
    document.set_sheets(vec![sheet("\n\n  p { background: url(a.png) }")]);
    document.paint();
    let moved = UsedImage {
        location: Location { line: 3, column: 7 },
        ..before
    };
    assert_eq!(document.images().collect::<Vec<_>>(), [&moved]);
    assert_eq!(document.images_revision(), revision);
    document.set_sheets(vec![sheet("p { background: url(b.png) }")]);
    document.paint();
    assert_ne!(document.images_revision(), revision);
}

#[test]
fn an_image_named_twice_is_one_and_keeps_its_id_while_its_elements_are_styled_anew() {
    let css = "p { background: url(a.png), linear-gradient(red, blue), url(a.png) } \
               .b { color: red } .c { background-image: url(a.png) }";
    let mut document = painted(css, "<p></p>");
    assert_eq!(names(&document), ["a.png"], "one, though named twice");
    let body = document.dom().body().unwrap();
    let p = document.dom().first_child(body).unwrap();
    let id = id_of(&document, "a.png");
    for class in ["b", "c"] {
        document.dom_mut().add_class(p, class).unwrap();
        document.paint();
    }
    let holder = document.dom_mut().create_element("p").unwrap();
    document.dom_mut().append_child(body, holder).unwrap();
    document.paint();
    assert_eq!(names(&document), ["a.png"]);
    assert_eq!(id_of(&document, "a.png"), id);
    // The first element has it from another rule than the second.
    let column = css.find(".c { ").unwrap() as u32 + 6;
    let location = document.images().next().unwrap().location;
    assert_eq!(location, Location { line: 1, column });
}

#[test]
fn an_image_behind_an_inline_element_comes_and_goes_without_layout() {
    let css = "body { margin: 0; font: 10px Ahem }";
    let mut document = painted(css, "<p>a<span>b</span></p>");
    let body = document.dom().body().unwrap();
    let p = document.dom().first_child(body).unwrap();
    let text = document.dom().first_child(p).unwrap();
    let span = document.dom().next_sibling(text).unwrap();
    let only_painted = Work {
        painted: 1,
        ..Work::default()
    };
    let set = |document: &mut Document, value: &str| {
        let dom = document.dom_mut();
        dom.set_style_property(span, "background-image", value)
            .unwrap();
    };
    let styled = Work {
        styled: 1,
        ..only_painted
    };
    let came = work(&mut document, |document| set(document, "url(a.png)"));
    assert_eq!(came, styled);
    let loaded = work(&mut document, |document| load(document, "a.png", 2, 2));
    assert_eq!(loaded, only_painted);
    assert_eq!(files(&document).len(), 1);
    let went = work(&mut document, |document| set(document, "none"));
    assert_eq!(went, styled);
    assert_eq!(files(&document).len(), 0);
}

#[test]
fn an_image_that_loaded_and_then_fails_or_loads_again_paints_nothing_until_it_is_there() {
    let css = "p { margin: 0; height: 10px; background: url(a.png) }";
    let mut document = painted(css, "<p></p><p></p>");
    let loaded = ImageState::Loaded {
        width: 4,
        height: 4,
    };
    for (state, count) in [
        (loaded, 2),
        (ImageState::Failed, 0),
        (loaded, 2),
        (ImageState::Loading, 0),
        (ImageState::Failed, 0),
    ] {
        let id = id_of(&document, "a.png");
        document.set_image(id, state);
        document.paint();
        assert_eq!(files(&document).len(), count, "{state:?}");
        assert_eq!(document.image(id).unwrap().state, state);
    }
}

#[test]
fn an_image_comes_and_goes_with_the_media_query_and_the_subtree_that_name_it() {
    let css = "@media (min-width: 150px) { p { background: url(wide.png) } } \
               b { background: url(b.png) }";
    let mut document = painted(css, "<div><p></p><b></b></div>");
    assert_eq!(names(&document), ["b.png"]);
    let width = |document: &mut Document, width| {
        document.set_viewport(Viewport { width, ..VIEWPORT });
        document.paint();
    };
    width(&mut document, 150.0);
    assert_eq!(names(&document), ["b.png", "wide.png"]);
    width(&mut document, 149.0);
    assert_eq!(names(&document), ["b.png"]);
    width(&mut document, 150.0);
    load(&mut document, "b.png", 1, 1);
    let body = document.dom().body().unwrap();
    let div = document.dom().first_child(body).unwrap();
    let dom = document.dom_mut();
    dom.set_style_property(div, "display", "none").unwrap();
    document.paint();
    assert_eq!(names(&document), ["b.png", "wide.png"]);
    document.dom_mut().remove(div);
    document.paint();
    assert_eq!(names(&document), [""; 0]);
}
