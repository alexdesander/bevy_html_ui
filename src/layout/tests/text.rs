//! Lines of text: where they break, and what limits them.

use super::*;
use crate::{limits::MAX_INLINE_SPANS, test_support::TestFonts};

#[test]
fn lines_measured_at_one_width_and_broken_for_another_since_are_broken_again_to_be_placed() {
    // The flex item sizes its inline-block at its widest, then at its
    // narrowest, then lays it out at its widest again.
    let document = laid_out(
        "body { margin: 0; font: 10px Ahem } #f { display: flex; width: 100px } \
         i { display: inline-block }",
        "<div id=\"f\"><div>xx <i id=\"a\">aaa bbb</i></div></div>",
    );
    assert_eq!(rect(&document, "a"), Some([30.0, 0.0, 70.0, 10.0]));
    let a = document.dom().element_by_id("a").unwrap();
    let text = document.dom().first_child(a).unwrap();
    assert_eq!(
        document.text_fragments(text),
        [Rect {
            x: 30.0,
            y: 0.0,
            width: 70.0,
            height: 10.0
        }]
    );
}

#[test]
fn a_line_breaks_after_an_element_that_ends_in_white_space_with_more_of_it_behind() {
    let document = laid_out(
        "body { margin: 0; font: 10px Ahem } div { width: 60px } b { padding: 0 2px }",
        "<div><b>aaa </b> <i id=\"i\">bbb</i></div>",
    );
    assert_eq!(rect(&document, "i"), Some([0.0, 10.0, 30.0, 10.0]));
}

#[test]
fn scripts_without_spaces_break_between_words_only_with_complex_scripts() {
    // Thai, Lao, Khmer and Burmese: words without a space between them,
    // one space, one more word.
    for (words, more) in [
        (&["สวัสดี", "ชาว", "โลก"][..], "โลก"),
        (&["ສະບາຍດີ", "ໂລກ"], "ໂລກ"),
        (&["សួស្តី", "ពិភពលោក"], "ពិភពលោក"),
        (&["မြန်မာ", "စာ"], "စာ"),
    ] {
        let text = format!("{} {more}", words.concat());
        // Too narrow for a word: a line per place where one may end.
        let document = laid_out(
            "body { font: 10px Ahem } p { width: 1px }",
            &format!("<p id=\"p\">{text}</p>"),
        );
        let p = document.dom().element_by_id("p").unwrap();
        let lines = document
            .text_fragments(document.dom().first_child(p).unwrap())
            .len();
        let expected = match cfg!(feature = "complex-scripts") {
            true => words.len() + 1,
            false => 2,
        };
        assert_eq!(lines, expected, "{text}");
    }
}

#[test]
fn text_in_families_that_are_not_loaded_falls_back_to_the_loaded_fonts() {
    for family in ["NoSuchFont", "serif", "NoSuchFont, monospace"] {
        let document = laid_out(
            &format!("body {{ margin: 0; font: 10px {family} }}"),
            "<p id=\"p\">abc</p>",
        );
        let p = document.dom().element_by_id("p").unwrap();
        let text = document.dom().first_child(p).unwrap();
        // Ahem's glyphs are 1 em squares.
        assert_eq!(
            document.text_fragments(text),
            [Rect {
                x: 0.0,
                y: 10.0,
                width: 30.0,
                height: 10.0
            }],
            "{family}"
        );
    }
}

#[test]
fn without_a_font_text_takes_no_space() {
    let mut fonts = TestFonts::ahem();
    fonts.fonts = parley::FontContext {
        collection: parley::fontique::Collection::new(parley::fontique::CollectionOptions {
            shared: false,
            system_fonts: false,
        }),
        source_cache: Default::default(),
    };
    fonts.generation = 2;
    let mut document = laid_out(
        "body { margin: 0 } i { display: inline-block; width: 5px; height: 5px }",
        "<p id=\"p\">some text <b>and more</b><i></i><br>text</p>",
    );
    document.set_viewport(Viewport {
        width: 100.0,
        ..VIEWPORT
    });
    assert!(document.update_layout(&mut fonts.env()).is_empty());
    assert_eq!(rect(&document, "p"), Some([0.0, 16.0, 100.0, 0.0]));
    let p = document.dom().element_by_id("p").unwrap();
    let text = document.dom().first_child(p).unwrap();
    assert_eq!(document.text_fragments(text), []);
}

#[test]
fn tabs_past_the_span_limit_lay_out_as_text_and_it_is_said() {
    let text = "a\t".repeat(MAX_INLINE_SPANS + 100);
    let mut document = new_document(
        "body { margin: 0; font: 10px Ahem } p { margin: 0; white-space: pre }",
        &format!("<p>{text}</p>"),
        VIEWPORT,
    );
    let diagnostics = document.lay_out();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let dom = document.dom();
    let p = dom.first_child(dom.body().unwrap()).unwrap();
    let fragments = document.text_fragments(dom.first_child(p).unwrap());
    // `a`, the way to the stop 8 spaces in, `a`, and so on.
    let first: Vec<[f32; 2]> = fragments[..3]
        .iter()
        .map(|rect| [rect.x, rect.width])
        .collect();
    assert_eq!(first, [[0.0, 10.0], [10.0, 70.0], [80.0, 10.0]]);
    assert!(fragments.iter().all(|rect| rect.x.is_finite()));
}

#[test]
fn past_the_span_limit_the_rest_of_the_text_takes_the_style_around_it_and_it_is_said_once() {
    let spans = "<b>x</b> ".repeat(MAX_INLINE_SPANS / 2 + 10);
    let mut document = new_document(
        "body { margin: 0; font: 10px Ahem } p { margin: 0 }",
        &format!("<p>{spans}<br>end</p>"),
        VIEWPORT,
    );
    let diagnostics = document.lay_out();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics[0]
            .diagnostic
            .message
            .contains("more than 16384 elements and texts"),
        "{diagnostics:?}"
    );
    let dom = document.dom();
    let p = dom.first_child(dom.body().unwrap()).unwrap();
    let b = |index: usize| {
        dom.children(p)
            .filter(|&node| dom.tag(node) == Some("b"))
            .nth(index)
    };
    // A `b` within the limit has a box; one past it has none, but its
    // text still takes space, and the line break still breaks.
    assert_eq!(
        document.border_box(b(0).unwrap()),
        Some(Rect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0
        })
    );
    assert_eq!(
        document.border_box(b(MAX_INLINE_SPANS / 2 + 5).unwrap()),
        None
    );
    let lines = document.border_box(p).unwrap().height / 10.0;
    assert!(lines >= 3.0, "{lines}");
    document.set_viewport(Viewport {
        width: 500.0,
        ..VIEWPORT
    });
    assert!(document.lay_out().is_empty());
}
