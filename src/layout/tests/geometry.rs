//! Where boxes are placed and how large they are.

use super::*;
use crate::Dom;

#[test]
fn align_content_moves_the_lines_of_a_block_as_it_moves_the_blocks_inside_one() {
    // A block of lines and a block of blocks, taller and shorter than
    // their content: the text and the atomic inline on its baseline, as
    // tall as its ascent, move as far as the paragraph does.
    for align in [
        "normal",
        "start",
        "center",
        "end",
        "space-around",
        "safe center",
    ] {
        for height in [100, 4] {
            let document = laid_out(
                &format!(
                    "body {{ margin: 0; font: 10px Ahem }} p {{ margin: 0 }} \
                     div {{ height: {height}px; align-content: {align} }} \
                     i {{ display: inline-block; width: 5px; height: 8px }}"
                ),
                "<div id=\"lines\">text<i id=\"i\"></i></div>\
                 <div id=\"blocks\"><p id=\"p\">text</p></div>",
            );
            let moved = rect(&document, "p").unwrap()[1] - height as f32;
            let case = format!("`{align}` in {height}px");
            assert_eq!(text_rects(&document, "lines")[0][1], moved, "{case}");
            assert_eq!(rect(&document, "i").unwrap()[1], moved, "{case}");
            if (align, height) == ("center", 100) {
                assert_eq!(moved, 45.0);
            }
        }
    }
}

#[test]
fn align_content_leaves_content_that_overflows_its_block_at_the_top() {
    for align in ["center", "end", "space-around"] {
        let document = laid_out(
            &format!(
                "body {{ margin: 0; font: 10px Ahem }} p {{ margin: 0; height: 10px }} \
                 div {{ width: 20px; height: 15px; align-content: {align} }}"
            ),
            "<div id=\"lines\">aa bb</div>\
             <div id=\"blocks\"><p id=\"p\"></p><p></p></div>",
        );
        assert_eq!(text_rects(&document, "lines")[0][1], 0.0, "`{align}`");
        assert_eq!(rect(&document, "p").unwrap()[1], 15.0, "`{align}`");
    }
}

#[test]
fn calc_mixes_px_and_percentages_of_the_containing_block() {
    let document = laid_out(
        "body { margin: 0 } #a { width: 400px; padding-left: calc(10px + 5%) } \
         #b { width: calc(50% - 20px); height: calc(10px + 10%); margin-left: calc(-10px + 10%) }",
        "<div id=\"a\"><div id=\"b\"></div></div>",
    );
    // The height's percentage has no definite height to refer to.
    assert_eq!(rect(&document, "b"), Some([80.0, 0.0, 180.0, 0.0]));
    assert_eq!(rect(&document, "a"), Some([0.0, 0.0, 450.0, 0.0]));
}

#[test]
fn a_calc_padding_that_comes_to_less_than_zero_is_zero_in_inline_layout() {
    let document = laid_out(
        "body { margin: 0; font: 10px Ahem } div { width: 100px } \
         #d { padding-left: calc(10px - 50%) } b { padding-left: calc(10px - 50%) } \
         i { display: inline-block; width: 5px; height: 5px; padding-top: calc(10px - 50%) }",
        "<div id=\"d\">ab</div><div><b id=\"b\">cd</b><i id=\"i\"></i></div>",
    );
    assert_eq!(text_rects(&document, "d"), [[0.0, 0.0, 20.0, 10.0]]);
    assert_eq!(text_rects(&document, "b"), [[0.0, 10.0, 20.0, 10.0]]);
    assert_eq!(rect(&document, "b"), Some([0.0, 10.0, 20.0, 10.0]));
    assert_eq!(rect(&document, "i"), Some([20.0, 13.0, 5.0, 5.0]));
}

#[test]
fn absolute_boxes_are_placed_against_their_containing_block_in_document_coordinates() {
    let document = laid_out(
        "body { margin: 0 } #cb { position: relative; margin: 10px; padding: 5px; border: 2px solid; \
         width: 100px; height: 100px } \
         #abs { position: absolute; left: 3px; top: 4px; width: 10px; height: 10px } \
         #fixed { position: fixed; right: 0; bottom: 0; width: 20px; height: 30px }",
        "<div id=\"cb\"><div><div id=\"abs\"></div><div id=\"fixed\"></div></div></div>",
    );
    assert_eq!(rect(&document, "abs"), Some([15.0, 16.0, 10.0, 10.0]));
    assert_eq!(rect(&document, "fixed"), Some([780.0, 570.0, 20.0, 30.0]));
}

#[test]
fn a_fixed_box_inside_a_fixed_size_block_follows_a_new_viewport() {
    let mut document = laid_out(
        "body { margin: 0 } #p { width: 100px; height: 100px } \
         #f { position: fixed; right: 0; bottom: 0; width: 10px; height: 10px }",
        "<div id=\"p\"><div><div id=\"f\"></div></div></div>",
    );
    assert_eq!(rect(&document, "f"), Some([790.0, 590.0, 10.0, 10.0]));
    document.set_viewport(Viewport {
        width: 1000.0,
        height: 300.0,
        scale: 1.0,
    });
    document.lay_out();
    assert_eq!(rect(&document, "p"), Some([0.0, 0.0, 100.0, 100.0]));
    assert_eq!(rect(&document, "f"), Some([990.0, 290.0, 10.0, 10.0]));
}

#[test]
fn the_root_follows_a_new_viewport_width_with_its_margins_and_max_width() {
    let root = "margin: 0 30px 0 50px; max-width: 600px; padding: 0 5px; border-left: 2px solid";
    for display in ["block", "flex"] {
        let mut document = laid_out(
            &format!(
                "html {{ display: {display}; {root} }} \
                 body {{ margin: 0; flex: 1; height: 20px }} #a {{ width: 50%; height: 10px }}"
            ),
            "<div id=\"a\"></div>",
        );
        let html = document.dom().document_element().unwrap();
        let body = document.dom().body().unwrap();
        // The viewport less the margins, padding and border, up to the
        // maximum width.
        for (viewport, content) in [(800.0, 600.0), (400.0, 308.0), (1200.0, 600.0)] {
            document.set_viewport(Viewport {
                width: viewport,
                ..VIEWPORT
            });
            document.lay_out();
            let boxes = [html, body].map(|node| document.border_box(node));
            let expected = [
                Rect {
                    x: 50.0,
                    y: 0.0,
                    width: content + 12.0,
                    height: 20.0,
                },
                Rect {
                    x: 57.0,
                    y: 0.0,
                    width: content,
                    height: 20.0,
                },
            ]
            .map(Some);
            assert_eq!(boxes, expected, "{display} at {viewport}");
            assert_eq!(rect(&document, "a"), Some([57.0, 0.0, content / 2.0, 10.0]));
        }
    }
}

#[test]
fn a_viewport_without_a_finite_positive_size_lays_out_as_an_empty_one() {
    let mut document = laid_out("#a { width: 50%; height: 10px }", "<div id=\"a\"></div>");
    for (width, height) in [
        (f32::NAN, f32::NAN),
        (f32::INFINITY, f32::NEG_INFINITY),
        (-100.0, -1.0),
    ] {
        document.set_viewport(Viewport {
            width,
            height,
            scale: 1.0,
        });
        document.lay_out();
        assert_eq!(rect(&document, "a"), Some([8.0, 8.0, 0.0, 10.0]), "{width}");
        let (width, height) = document.content_size();
        assert!(width.is_finite() && height.is_finite(), "{width} {height}");
    }
}

#[test]
fn the_content_size_covers_boxes_past_the_viewport() {
    let document = laid_out(
        "#a { width: 1000px; height: 700px } #b { position: absolute; left: 900px; top: 50px; width: 200px; height: 10px }",
        "<div id=\"a\"></div><div id=\"b\"></div>",
    );
    assert_eq!(document.content_size(), (1100.0, 716.0));
    // Fixed boxes stay in the viewport when it scrolls; an absolute box
    // inside one moves with it.
    let document = laid_out(
        "#f { position: fixed; left: 900px; top: 700px; width: 200px; height: 10px } \
         #r { position: relative; height: 10px } \
         #g { position: fixed; left: 0; top: 2000px; width: 3000px; height: 10px } \
         #a { position: absolute; left: 1000px; top: 1000px; width: 10px; height: 10px }",
        "<div id=\"f\"></div><div id=\"r\"><div id=\"g\"><div id=\"a\"></div></div></div>",
    );
    assert_eq!(rect(&document, "g"), Some([0.0, 2000.0, 3000.0, 10.0]));
    assert_eq!(rect(&document, "a"), Some([1000.0, 3000.0, 10.0, 10.0]));
    assert_eq!(document.content_size(), (800.0, 600.0));
    let empty = Document::new(Dom::new());
    assert_eq!(empty.content_size(), (0.0, 0.0));
}

#[test]
fn lines_in_a_scroll_container_break_beside_its_scrollbar() {
    let document = laid_out(
        "body { margin: 0; font: 10px Ahem } div { width: 60px; height: 20px } \
         #s { overflow-y: scroll } #a { overflow: auto }",
        "<div id=\"s\">aaa bb</div><div id=\"a\">aaa bb cc dd ee ff</div>",
    );
    assert_eq!(
        text_rects(&document, "s"),
        [[0.0, 0.0, 30.0, 10.0], [0.0, 10.0, 20.0, 10.0]]
    );
    assert_eq!(text_rects(&document, "a").len(), 6);
    let a = document.dom().element_by_id("a").unwrap();
    assert_eq!(document.scroll_range(a), Some((0.0, 40.0)));
}

#[test]
fn an_auto_scrollbar_goes_once_the_content_fits_without_it_though_not_beside_it() {
    // Two 45 px items a row in 100 px, one in the 85 px beside a bar.
    let css = "body { margin: 0 } #a { display: flex; flex-wrap: wrap; width: 100px; \
               height: 50px; overflow: auto } #a div { flex: none; width: 45px; height: 20px }";
    let items = |count: usize| format!("<div id=\"a\">{}</div>", "<div></div>".repeat(count));
    let mut document = laid_out(css, &items(5));
    let a = document.dom().element_by_id("a").unwrap();
    assert_eq!(document.scroll_range(a), Some((0.0, 50.0)));
    assert!(document.scrollbar_at(95.0, 10.0).is_some());
    let last = document.dom().last_child(a).unwrap();
    document.dom_mut().remove(last);
    document.lay_out();
    let fresh = laid_out(css, &items(4));
    let fresh_a = fresh.dom().element_by_id("a").unwrap();
    assert_eq!(fresh.scroll_range(fresh_a), Some((0.0, 0.0)));
    assert_eq!(document.scroll_range(a), Some((0.0, 0.0)));
    assert_eq!(document.scrollbar_at(95.0, 10.0), None);
    let second = |document: &Document, a| {
        let first = document.dom().first_child(a).unwrap();
        document.border_box(document.dom().next_sibling(first).unwrap())
    };
    assert_eq!(second(&document, a), second(&fresh, fresh_a));
}
