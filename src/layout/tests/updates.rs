//! What a change lays out, shapes or places again, and what it keeps.

use super::*;
use crate::{dump, test_support::TestFonts};

#[test]
fn a_new_viewport_lays_out_again_and_an_unchanged_document_does_no_layout() {
    let mut document = laid_out(
        "body { margin: 0 } #a { width: 50%; height: 10vh }",
        "<div id=\"a\"></div>",
    );
    assert_eq!(rect(&document, "a"), Some([0.0, 0.0, 400.0, 60.0]));
    let work = *document.work();
    assert!(work.laid_out > 0);
    document.lay_out();
    assert_eq!(document.work().laid_out, work.laid_out);
    document.set_viewport(Viewport {
        width: 1000.0,
        height: 200.0,
        scale: 1.0,
    });
    document.lay_out();
    assert_eq!(rect(&document, "a"), Some([0.0, 0.0, 500.0, 20.0]));
    assert!(document.work().laid_out > work.laid_out);
    assert_eq!(document.content_size(), (1000.0, 200.0));
}

/// A document of paragraphs of text, `width` px wide.
fn paragraphs(width: f32) -> Document {
    let mut document = laid_out(
        "body { margin: 0; font: 10px Ahem } p { margin: 0 } span { padding: 0 2px }",
        "<p>one two <span>three</span> four</p><p>five six seven</p><div>eight <i>nine</i></div>",
    );
    document.set_viewport(Viewport { width, ..VIEWPORT });
    document.lay_out();
    document
}

#[test]
fn a_new_width_breaks_lines_again_without_shaping_and_an_unchanged_document_does_neither() {
    let mut document = paragraphs(800.0);
    let work = *document.work();
    assert_eq!(work.shaped, 3);
    assert!(work.broken >= 3, "{work:?}");
    let text = document
        .dom()
        .first_child(document.dom().body().unwrap())
        .unwrap();
    let text = document.dom().first_child(text).unwrap();
    assert_eq!(document.text_fragments(text).len(), 1);
    document.lay_out();
    assert_eq!(*document.work(), work);
    document.set_viewport(Viewport {
        width: 50.0,
        ..VIEWPORT
    });
    document.lay_out();
    assert_eq!(document.work().shaped, work.shaped);
    assert!(document.work().broken > work.broken);
    assert_eq!(document.text_fragments(text).len(), 2);
}

#[test]
fn changed_flex_text_keeps_only_the_layout_its_measures_allow() {
    let css = "body { margin: 0; font: 10px Ahem } .row { display: flex; width: 100px; \
               align-items: baseline } #value { flex: 1; text-align: right } i { width: 70px }";
    let body = |value: &str| {
        format!("<div class=row><i></i><span id=value>{value}</span></div><p>below</p>")
    };
    let mut document = laid_out(css, &body("12"));
    document.paint();
    let value = document.dom().element_by_id("value").unwrap();
    let text = document.dom().first_child(value).unwrap();
    for next in ["34", "12", "12345", "12 34", "56789", "1", "2"] {
        let before = *document.work();
        document.dom_mut().set_text(text, next).unwrap();
        document.paint();
        if next == "34" {
            assert_eq!(document.work().laid_out, before.laid_out);
        }
        if next == "12" {
            assert_eq!(document.work().shaped, before.shaped);
        }
        let mut fresh = laid_out(css, &body(next));
        fresh.paint();
        assert_eq!(dump::boxes(&document), dump::boxes(&fresh), "{next}");
        assert_eq!(
            dump::display_list(&document),
            dump::display_list(&fresh),
            "{next}"
        );
    }
}

#[test]
fn resizing_a_fill_and_changing_flex_siblings_matches_a_fresh_panel() {
    let css = "body { margin: 0; font: 10px Ahem } section { position: absolute; bottom: 0; width: 100px } \
               .row { display: flex } #bar, span { flex: 1 } #bar { height: 8px } \
               #fill { height: 100%; background: red } span { text-align: right }";
    let body = |width: &str, a: &str, b: &str| {
        format!(
            "<section><div class=row><div id=bar><div id=fill style='width:{width}'></div></div><i>HP</i></div>\
                 <div class=row><span id=a>{a}</span><span id=b>{b}</span></div></section>"
        )
    };
    let mut document = laid_out(css, &body("10%", "1", "2"));
    document.paint();
    let text = |id| {
        document
            .dom()
            .first_child(document.dom().element_by_id(id).unwrap())
            .unwrap()
    };
    let (a, b) = (text("a"), text("b"));
    let fill = document.dom().element_by_id("fill").unwrap();
    for (width, left, right) in [
        ("70%", "123", "45"),
        ("130%", "123456", "7"),
        ("90px", "12 34 56", "7890"),
        ("10%", "1", "2"),
    ] {
        document
            .dom_mut()
            .set_attribute(fill, "style", &format!("width:{width}"))
            .unwrap();
        document.dom_mut().set_text(a, left).unwrap();
        document.dom_mut().set_text(b, right).unwrap();
        document.paint();
        let mut fresh = laid_out(css, &body(width, left, right));
        fresh.paint();
        assert_eq!(dump::boxes(&document), dump::boxes(&fresh), "{width}");
        assert_eq!(
            dump::display_list(&document),
            dump::display_list(&fresh),
            "{width}"
        );
    }
}

#[test]
fn a_changed_text_shapes_only_its_own_inline_root_again() {
    let mut document = laid_out(
        "body { margin: 0; font: 10px Ahem } p { margin: 0 }",
        "<p id=\"a\">one two</p><p id=\"b\">three</p><p id=\"c\">four</p>",
    );
    let shaped = document.work().shaped;
    let b = document.dom().element_by_id("b").unwrap();
    let text = document.dom().first_child(b).unwrap();
    document.dom_mut().set_text(text, "three and more").unwrap();
    document.lay_out();
    assert_eq!(document.work().shaped, shaped + 1);
    assert_eq!(text_rects(&document, "b"), [[0.0, 10.0, 140.0, 10.0]]);
    assert_eq!(text_rects(&document, "c"), [[0.0, 20.0, 40.0, 10.0]]);
}

#[test]
fn a_new_text_align_or_padding_alone_places_the_shaped_text_again_without_shaping() {
    let mut document = laid_out(
        "body { margin: 0; font: 10px Ahem } div { width: 100px } b { padding: 0 2px }",
        "<div id=\"d\">ab <b id=\"b\">cd</b> ef</div>",
    );
    assert_eq!(text_rects(&document, "d"), [[0.0, 0.0, 30.0, 10.0]]);
    let shaped = document.work().shaped;
    let div = document.dom().element_by_id("d").unwrap();
    let b = document.dom().element_by_id("b").unwrap();
    document
        .dom_mut()
        .set_attribute(div, "style", "text-align: right")
        .unwrap();
    document.lay_out();
    assert_eq!(text_rects(&document, "d"), [[16.0, 0.0, 30.0, 10.0]]);
    document
        .dom_mut()
        .set_attribute(b, "style", "padding: 0 5px")
        .unwrap();
    document.lay_out();
    // The line is 6px wider and still ends at the right edge.
    assert_eq!(text_rects(&document, "d"), [[10.0, 0.0, 30.0, 10.0]]);
    assert_eq!(text_rects(&document, "b"), [[45.0, 0.0, 20.0, 10.0]]);
    let b = rect(&document, "b")
        .unwrap()
        .map(|n| (n * 64.0).round() / 64.0);
    assert_eq!(b, [40.0, 0.0, 30.0, 10.0]);
    assert_eq!(document.work().shaped, shaped);
}

#[test]
fn a_new_font_generation_shapes_every_inline_root_again() {
    let mut fonts = TestFonts::ahem();
    let mut document = paragraphs(800.0);
    document.update_layout(&mut fonts.env());
    let shaped = document.work().shaped;
    document.update_layout(&mut fonts.env());
    assert_eq!(document.work().shaped, shaped);
    fonts.generation += 1;
    document.update_layout(&mut fonts.env());
    assert_eq!(document.work().shaped, shaped + 3);
}
