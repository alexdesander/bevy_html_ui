//! Changes of backgrounds and borders, and the boxes that paint them.

use super::*;
use crate::{ImageState, css::SelectorList, dump};

/// Inline elements on short lines: a plain one, a relatively positioned one,
/// one with padding, and one that a block splits. There is also a block.
const INLINE_BODY: &str = "<div id=\"a\">xxxx<b class=\"t\"> yyyy</b> <i class=\"t rel\"> z\
     <u class=\"abs\"></u> zz</i> <b class=\"t pad\">w</b></div>\
     <p class=\"t\">block</p><span class=\"t\">in<div>block</div> out</span>";

#[test]
fn a_change_of_any_background_property_paints_once_and_lays_out_nothing() {
    let css = "body { margin: 0; font: 10px Ahem; width: 40px } .rel { position: relative } \
               .pad { padding: 2px 3px; border: 1px solid } p { padding: 5px } \
               .abs { position: absolute; left: 0; right: 0; height: 2px }";
    let declarations = [
        ("background-color: red", "background-color: transparent"),
        ("background-color: transparent", "background-color: blue"),
        (
            "background-image: none",
            "background-image: linear-gradient(red, blue)",
        ),
        (
            "background-image: linear-gradient(red, blue)",
            "background-image: linear-gradient(red, lime)",
        ),
        (
            "background: linear-gradient(red, blue)",
            "background: linear-gradient(red, blue) 5px 0",
        ),
        (
            "background: linear-gradient(red, blue)",
            "background: linear-gradient(red, blue) 0 5px",
        ),
        (
            "background: linear-gradient(red, blue)",
            "background: linear-gradient(red, blue) 0 0 / 5px",
        ),
        (
            "background: linear-gradient(red, blue) 0 0 / 5px 5px",
            "background: linear-gradient(red, blue) 0 0 / 5px 5px no-repeat",
        ),
        (
            "background: linear-gradient(red, blue) 0 0 / 7px 5px",
            "background: linear-gradient(red, blue) 0 0 / 7px 5px; background-origin: content-box",
        ),
        (
            "background: linear-gradient(red, blue)",
            "background: linear-gradient(red, blue); background-clip: content-box",
        ),
        (
            "background: linear-gradient(red, currentcolor)",
            "background: linear-gradient(red, currentcolor); color: blue",
        ),
        ("box-shadow: none", "box-shadow: 1px 2px 3px red"),
        ("box-shadow: inset 1px 1px", "box-shadow: inset 2px 1px"),
        (
            "box-shadow: 1px 1px 2px",
            "box-shadow: 1px 1px 2px; color: blue",
        ),
        (
            "border: 1px solid",
            "border: 1px solid; border-image: linear-gradient(red, blue) 1",
        ),
        (
            "border: 2px solid; border-image: linear-gradient(red, blue) 1",
            "border: 2px solid; border-image: linear-gradient(red, blue) 1 / 1px / 1px",
        ),
    ];
    for (first, second) in declarations {
        let (mut document, mut fonts, sheets) = updated(css, INLINE_BODY);
        let selectors = SelectorList::parse(".t").unwrap();
        let dom = document.dom();
        let targets = dom.query_selector_all(dom.root(), &selectors);
        for &target in &targets {
            let dom = document.dom_mut();
            dom.set_attribute(target, "style", first).unwrap();
        }
        document.update(&mut fonts.env());
        for (from, to) in [(first, second), (second, first)] {
            for &target in &targets {
                let before = document.display_list().revision;
                document
                    .dom_mut()
                    .set_attribute(target, "style", to)
                    .unwrap();
                let (work, computed) = update(&mut document, &mut fonts);
                assert_eq!(
                    (work.boxed, work.laid_out, work.shaped, work.broken),
                    (0, 0, 0, 0),
                    "{from} to {to}"
                );
                assert!(computed.is_empty(), "{from} to {to}");
                assert_eq!(work.painted, 1, "{from} to {to}");
                // The other elements may have no room for a difference.
                if document.dom().tag(target) == Some("p") {
                    let revision = document.display_list().revision;
                    assert_ne!(revision, before, "{from} to {to} does not show");
                }
                compare(&document, &sheets, &mut fonts)
                    .unwrap_or_else(|error| panic!("{from} to {to}: {error}"));
            }
        }
    }
}

#[test]
fn a_border_color_places_the_tiles_of_a_background_again_also_without_a_width() {
    let css = "body { margin: 0; font: 10px Ahem } p { margin: 0.3px; height: 20.4px; \
               background: linear-gradient(red, blue) 0 0 / 8px 7px space padding-box border-box }";
    let (mut document, mut fonts, sheets) = updated(css, "<p></p>");
    let body = document.dom().body().unwrap();
    let p = document.dom().first_child(body).unwrap();
    for style in [
        "border-left-color: rgba(0, 0, 0, 0.5)",
        "border-color: red rgba(0, 0, 0, 0.5) rgba(0, 0, 0, 0.5) red",
        "border-color: rgba(0, 0, 0, 0.5)",
        "color: blue",
        "color: transparent",
    ] {
        document.dom_mut().set_attribute(p, "style", style).unwrap();
        let before = document.display_list().revision;
        let (work, computed) = update(&mut document, &mut fonts);
        let expected = Work {
            styled: 1,
            painted: 1,
            ..Work::default()
        };
        assert_eq!(work, expected, "{style}");
        assert!(computed.is_empty(), "{style}");
        assert_ne!(document.display_list().revision, before, "{style}");
        compare(&document, &sheets, &mut fonts).unwrap();
    }
}

#[test]
fn a_background_given_in_other_words_or_by_a_variable_paints_nothing_again() {
    let css = "body { margin: 0; font: 10px Ahem } \
               p { background: linear-gradient(red 1em, blue) 1em 0 / 2em 5px, lime }";
    let (mut document, mut fonts, sheets) = updated(css, "<p>text</p><p></p>");
    let body = document.dom().body().unwrap();
    let p = document.dom().first_child(body).unwrap();
    let revision = document.display_list().revision;
    for style in [
        "background-image: linear-gradient(to bottom, #f00 10px, rgb(0, 0, 255)), none",
        "background-size: 20px 5px, auto; background-position: left 10px top 0px, 0% 0%",
        "--i: linear-gradient(red 1em, blue); background-image: var(--i), none",
        "--i: none; background-repeat: repeat, repeat",
        "background: lime; background: linear-gradient(red 1em, blue) 1em 0px / 2em 5px, lime",
    ] {
        document.dom_mut().set_attribute(p, "style", style).unwrap();
        let (work, computed) = update(&mut document, &mut fonts);
        let expected = Work {
            styled: 1,
            ..Work::default()
        };
        assert_eq!(work, expected, "{style}");
        assert!(computed.is_empty(), "{style}");
        assert_eq!(document.display_list().revision, revision, "{style}");
        compare(&document, &sheets, &mut fonts).unwrap();
    }
}

#[test]
fn a_changed_background_reaches_the_elements_that_inherit_it_and_lays_out_nothing() {
    let css = "body { margin: 0; font: 10px Ahem } \
               div { background: linear-gradient(red, blue) 0 0 / 5px 5px } \
               b { background: inherit; padding: 1px } i { background-size: inherit } \
               u { background: inherit; background-image: linear-gradient(lime, blue) }";
    let body = "<div><p>a<b>b</b></p><p><i>c</i></p><b>d<b>e</b></b><u>f</u></div>";
    let (mut document, mut fonts, sheets) = updated(css, body);
    let dom = document.dom();
    let div = dom.first_child(dom.body().unwrap()).unwrap();
    for (style, images) in [
        ("background-image: radial-gradient(red, lime)", 4),
        ("background-size: 7px 7px", 4),
        ("background: none", 1),
        ("background-image: none", 1),
        ("", 4),
    ] {
        document
            .dom_mut()
            .set_attribute(div, "style", style)
            .unwrap();
        let before = document.display_list().revision;
        let (work, computed) = update(&mut document, &mut fonts);
        assert_eq!(
            (
                work.boxed,
                work.laid_out,
                work.shaped,
                work.broken,
                work.painted
            ),
            (0, 0, 0, 0, 1),
            "{style}"
        );
        assert!(computed.is_empty(), "{style}");
        assert_ne!(document.display_list().revision, before, "{style}");
        compare(&document, &sheets, &mut fonts).unwrap();
        let list = dump::display_list(&document);
        let painted = list.lines().filter(|line| line.starts_with("image "));
        assert_eq!(painted.count(), images, "{style}");
    }
}

#[test]
fn an_inline_element_gets_its_box_at_a_line_end_with_its_background_and_loses_it_again() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem; width: 60px }",
        "<div>aaaaaa<b id=\"b\"> bbb</b></div>",
    );
    let b = document.dom().element_by_id("b").unwrap();
    let boxes = |document: &Document| {
        let root = document.boxes.inline_roots(b)[0];
        document.boxes.inline(root).unwrap().fragments_of(b).count()
    };
    assert_eq!(boxes(&document), 1);
    for (style, count) in [
        ("background: linear-gradient(red, blue)", 2),
        ("background: none", 1),
        ("background: red", 2),
        ("", 1),
        ("position: relative", 2),
    ] {
        document.dom_mut().set_attribute(b, "style", style).unwrap();
        document.update(&mut fonts.env());
        assert_eq!(boxes(&document), count, "{style}");
        compare(&document, &sheets, &mut fonts).unwrap();
    }
}

#[test]
fn images_and_texts_have_no_pseudo_elements_and_the_backgrounds_of_others_are_listed() {
    let (mut document, mut fonts, _) = updated(
        "*::before { content: \"x\" } p::before { background: url(p.png) } p.off::before { background: none }",
        "<p>a<br><img src=\"i.png\"></p>",
    );
    let dom = document.dom();
    let p = dom.children(dom.body().unwrap()).next().unwrap();
    for child in dom.children(p) {
        assert!(
            document
                .pseudo_style(child, PseudoElement::Before)
                .is_none()
        );
    }
    let listed = |document: &Document| -> Vec<String> {
        let mut urls: Vec<String> = document
            .images()
            .map(|image| image.source.url.to_string())
            .collect();
        urls.sort();
        urls
    };
    assert_eq!(listed(&document), ["i.png", "p.png"]);
    let id = document
        .images()
        .find(|image| &*image.source.url == "p.png")
        .unwrap()
        .id;
    document.set_image(
        id,
        ImageState::Loaded {
            width: 2,
            height: 2,
        },
    );
    document.update(&mut fonts.env());
    let dump = dump::display_list(&document);
    assert!(dump.contains("image p::before "), "{dump}");
    document.dom_mut().add_class(p, "off").unwrap();
    document.update(&mut fonts.env());
    assert_eq!(listed(&document), ["i.png"]);
}

#[test]
fn the_root_elements_box_is_painted_alone_unless_the_canvas_places_its_images_in_it() {
    let body = "<p>x</p>";
    // The body paints the canvas, and does not move with the root element.
    let canvas = "body { position: absolute; top: 0; left: 0; margin: 0; width: 50px; \
                  height: 50px; font: 10px Ahem; background: ";
    let images = "linear-gradient(red, blue) 0 0 / 10px 10px }";
    let cases = [
        (images, "border", "2px solid red", false),
        (images, "padding", "7px", false),
        ("rgb(9, 9, 9) }", "box-shadow", "1px 1px 3px red", true),
        ("rgb(9, 9, 9) }", "border", "2px solid red", true),
    ];
    for (background, property, value, patched) in cases {
        let (mut document, mut fonts, sheets) = updated(&format!("{canvas}{background}"), body);
        let revision = document.display_list().revision;
        let html = document.dom().document_element().unwrap();
        document
            .dom_mut()
            .set_style_property(html, property, value)
            .unwrap();
        checked_update(&mut document, &mut fonts).unwrap();
        compare(&document, &sheets, &mut fonts).unwrap();
        let change = document.display_list().change.as_ref();
        assert_eq!(
            change.is_some_and(|change| change.from == revision),
            patched,
            "{property}: {value} on the root element beside a background {background}"
        );
    }
}
