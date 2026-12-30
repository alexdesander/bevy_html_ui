//! Groups of what fades.

use super::*;

#[test]
fn what_an_element_that_fades_paints_is_a_group_and_a_single_box_fades_by_itself() {
    let cases: [(&str, &str, &[&str]); 8] = [
        // Two items are a picture, but one is not.
        (
            "#a { opacity: 0.5; background: red; border: 1px solid }",
            "<div id=\"a\"></div>",
            &["group div#a", "fill div#a", "border div#a", "end"],
        ),
        (
            "#a { opacity: 0.5; background: red; height: 5px }",
            "<div id=\"a\"></div>",
            &["fade div#a", "fill div#a", "end"],
        ),
        // Text is a picture, as glyphs can overlap.
        (
            "#a { opacity: 0.5 }",
            "<div id=\"a\">x</div>",
            &["group div#a", "text div#a", "end"],
        ),
        // A group in a group that holds nothing else.
        (
            "div { opacity: 0.5 }",
            "<div id=\"a\"><div id=\"b\">x</div></div>",
            &["fade div#a", "group div#b", "text div#b", "end", "end"],
        ),
        // Groups that hold nothing or do not show.
        (
            "#a { opacity: 0.5; height: 5px }",
            "<div id=\"a\"></div>",
            &[],
        ),
        (
            "#a { opacity: 0 } #b { opacity: 0.5; background: red }",
            "<div id=\"a\">x<div id=\"b\">y</div></div><p>z</p>",
            &["text p"],
        ),
        // Elements that do not fade.
        (
            "#a { opacity: 2; background: red }",
            "<div id=\"a\">x</div>",
            &["fill div#a", "text div#a"],
        ),
        // The root with the canvas, and an inline element.
        (
            "html { opacity: 0.5; background: blue } b { opacity: 0.5; background: red }",
            "<p>x<b>y</b></p>",
            &[
                "group html",
                "fill html",
                "text p",
                "group b",
                "fill b",
                "text b",
                "end",
                "end",
            ],
        ),
    ];
    for (css, body, expected) in cases {
        assert_eq!(order(&painted(css, body)), expected, "{css}");
    }
}

#[test]
fn a_block_fades_with_the_inline_elements_it_splits() {
    let document = painted(
        "span, b { opacity: 0.5 } div { background: red; opacity: 0.8; height: 5px }",
        "<p></p><section><span><b><div></div></b></span></section>",
    );
    assert_eq!(lines(&document, "fade"), ["fade div 0.2"]);
    // So does an absolutely positioned box that has only blocks beside it.
    let document = painted(
        "span { opacity: 0.5 } i { position: absolute; background: red; width: 5px; height: 5px }",
        "<section><span><div></div><i></i></span></section>",
    );
    assert_eq!(lines(&document, "fade"), ["fade i 0.5"]);
}

#[test]
fn groups_past_the_limits_fade_their_items_one_by_one_with_one_diagnostic() {
    use crate::{
        limits::{MAX_GROUP_DEPTH, MAX_GROUPS},
        test_support::TestFonts,
    };
    let nested = |depth: usize| {
        format!(
            "{}x{}",
            "<div class=\"g\">y".repeat(depth),
            "</div>".repeat(depth)
        )
    };
    for (body, pictures, limited) in [
        ("<p class=\"g\">x</p>".repeat(MAX_GROUPS), MAX_GROUPS, false),
        ("<p class=\"g\">x</p>".repeat(300), MAX_GROUPS, true),
        (nested(MAX_GROUP_DEPTH), MAX_GROUP_DEPTH, false),
        (nested(12), MAX_GROUP_DEPTH, true),
    ] {
        let viewport = Viewport {
            width: 100.0,
            height: 100.0,
            scale: 1.0,
        };
        let mut document = new_document(".g { opacity: 0.5 }", &body, viewport);
        let mut fonts = TestFonts::ahem();
        let diagnostics = document.update(&mut fonts.env());
        assert_eq!(diagnostics.len(), usize::from(limited), "{diagnostics:?}");
        assert_eq!(lines(&document, "group").len(), pictures);
        let others = lines(&document, "fade").len();
        assert_eq!(others > 0, limited);
        assert_eq!(lines(&document, "end").len(), pictures + others);
        // The diagnostic comes once, not with every list.
        let html = document.dom().document_element().unwrap();
        let dom = document.dom_mut();
        dom.set_attribute(html, "style", "background: red").unwrap();
        assert_eq!(document.update(&mut fonts.env()), Vec::new());
    }
}

#[test]
fn groups_end_also_where_the_list_is_full() {
    use crate::limits::MAX_PAINT_ITEMS;
    let layer = format!("linear-gradient({}, blue)", vec!["red"; 39].join(", "));
    let css = format!(
        "div {{ opacity: 0.5 }} p {{ height: 1px; background: {} }}",
        vec![format!("{layer} 0 0 / 2px 2px no-repeat"); 64].join(", ")
    );
    let count = MAX_PAINT_ITEMS / (64 * 41) + 2;
    let body = format!(
        "<div>{}<div>x<p></p></div></div><div>y</div>",
        "<div><p></p></div>".repeat(count)
    );
    let document = painted(&css, &body);
    let mut open = 0_u32;
    for item in &document.display_list().items {
        match item {
            Item::BeginGroup { .. } => open += 1,
            Item::EndGroup => open = open.checked_sub(1).unwrap(),
            _ => {}
        }
    }
    assert_eq!(open, 0);
    assert!(document.display_list().cut);
    assert!(document.display_list().items.len() <= MAX_PAINT_ITEMS);
}
