//! Which boxes a document generates, and the box dump.

use super::*;
use crate::{dump, html};

/// The kinds of the boxes, in tree order, each with its element's id or
/// `-` for an anonymous box.
fn kinds(document: &Document) -> Vec<(BoxKind, String)> {
    let boxes = &document.boxes;
    let mut order = Vec::new();
    let mut stack: Vec<BoxId> = boxes.root().into_iter().collect();
    while let Some(id) = stack.pop() {
        order.push(boxes.get(id));
        stack.extend(boxes.get(id).children.iter().rev());
    }
    order
        .into_iter()
        .map(|layout_box| {
            let name = layout_box
                .node
                .map(|owner| {
                    let node = owner.node();
                    let dom = document.dom();
                    dom.id(node)
                        .map(str::to_owned)
                        .or_else(|| dom.tag(node).map(str::to_owned))
                        .unwrap()
                })
                .unwrap_or_else(|| "-".to_owned());
            (layout_box.kind, name)
        })
        .collect()
}

#[test]
fn inline_content_beside_blocks_goes_into_anonymous_inline_roots() {
    let document = laid_out(
        "",
        "<div id=\"mixed\">text<div id=\"a\"></div><span>s</span> more <div id=\"b\"></div>\n  </div>\
         <div id=\"inline\"><span>only</span> inline</div><div id=\"empty\">\n  </div>",
    );
    use BoxKind::*;
    let expected = [
        (Block, "html"),
        (Block, "body"),
        (Block, "mixed"),
        (InlineRoot, "-"),
        (Block, "a"),
        (InlineRoot, "-"),
        (Block, "b"),
        (InlineRoot, "inline"),
        (Block, "empty"),
    ];
    let expected: Vec<(BoxKind, String)> = expected
        .into_iter()
        .map(|(kind, name)| (kind, name.to_owned()))
        .collect();
    assert_eq!(kinds(&document), expected);
}

#[test]
fn white_space_renders_only_where_white_space_keeps_it() {
    for (white_space, kind) in [
        ("normal", BoxKind::Block),
        ("nowrap", BoxKind::Block),
        ("pre-line", BoxKind::InlineRoot),
        ("pre", BoxKind::InlineRoot),
        ("pre-wrap", BoxKind::InlineRoot),
    ] {
        let document = laid_out(
            &format!("#a {{ white-space: {white_space} }}"),
            "<div id=\"a\">\n  </div>",
        );
        assert_eq!(kinds(&document)[2], (kind, "a".to_owned()), "{white_space}");
    }
    let document = laid_out("#a { white-space: pre-line }", "<div id=\"a\">  \t </div>");
    assert_eq!(kinds(&document)[2].0, BoxKind::Block);
}

#[test]
fn display_none_generates_no_box_for_its_subtree() {
    let document = laid_out(
        ".none { display: none }",
        "<div id=\"a\" class=\"none\"><div id=\"b\"></div></div><div id=\"c\"></div>",
    );
    assert_eq!(rect(&document, "a"), None);
    assert_eq!(rect(&document, "b"), None);
    assert_eq!(rect(&document, "c"), Some([8.0, 8.0, 784.0, 0.0]));
    let head = document
        .dom()
        .children(document.dom().document_element().unwrap());
    for node in head {
        if document.dom().tag(node) == Some("head") {
            assert_eq!(document.border_box(node), None);
        }
    }
}

#[test]
fn flex_items_follow_order_and_white_space_between_them_generates_nothing() {
    let document = laid_out(
        "#f { display: flex } #f > div { width: 10px; height: 10px } #b { order: -1 }",
        "<div id=\"f\">\n  <div id=\"a\"></div>\n  <div id=\"b\"></div> text <span id=\"c\"></span>\n</div>",
    );
    let flex = document.boxes.get(BoxId::from_index(2).unwrap());
    let names: Vec<String> = flex
        .children
        .iter()
        .map(|&id| {
            let node = document.boxes.get(id).node;
            let id = node.and_then(|node| document.dom().id(node.node()));
            id.unwrap_or("-").to_owned()
        })
        .collect();
    assert_eq!(names, ["b", "a", "-", "c"]);
    assert_eq!(rect(&document, "b"), Some([8.0, 8.0, 10.0, 10.0]));
    assert_eq!(rect(&document, "a"), Some([18.0, 8.0, 10.0, 10.0]));
}

#[test]
fn an_element_without_a_box_does_not_split_the_text_of_a_flex_container() {
    let document = laid_out(
        "#f { display: flex } .none { display: none } .abs { position: absolute }",
        "<div id=\"f\">a<i class=\"none\"></i>b<i id=\"abs\" class=\"abs\"></i>c</div>",
    );
    let names: Vec<String> = kinds(&document)[3..]
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    assert_eq!(names, ["-", "abs", "-"]);
}

#[test]
fn a_block_inside_an_inline_element_splits_its_inline_content_around_itself() {
    let document = laid_out(
        "body { margin: 0; font: 10px Ahem } #in { height: 7px }",
        "<span id=\"s\">ab<div id=\"in\"></div>c</span>",
    );
    use BoxKind::*;
    let body: Vec<BoxKind> = kinds(&document)[2..]
        .iter()
        .map(|(kind, _)| *kind)
        .collect();
    assert_eq!(body, [InlineRoot, Block, InlineRoot]);
    assert_eq!(rect(&document, "in"), Some([0.0, 10.0, 800.0, 7.0]));
    // The union of the part before the block, the block and the part
    // after it, as Chromium gives it.
    assert_eq!(rect(&document, "s"), Some([0.0, 0.0, 800.0, 27.0]));
}

#[test]
fn blocks_inside_nested_inline_elements_extend_and_move_every_element_they_split() {
    // Blocks at several levels of nesting; the outer element is
    // relatively positioned, which moves every block inside it.
    let blocks = "<div class=\"d\"></div>".repeat(3);
    let document = laid_out(
        "body { margin: 0; font: 10px Ahem } .d { height: 5px } #o { position: relative; left: 4px }",
        &format!(
            "<span id=\"o\">{blocks}<span id=\"m\">{blocks}<span id=\"i\">{blocks}</span></span></span>"
        ),
    );
    assert_eq!(rect(&document, "o"), Some([4.0, 0.0, 800.0, 45.0]));
    assert_eq!(rect(&document, "m"), Some([4.0, 15.0, 800.0, 30.0]));
    assert_eq!(rect(&document, "i"), Some([4.0, 30.0, 800.0, 15.0]));
}

#[test]
fn blocks_inside_deeply_nested_inline_elements_take_memory_in_proportion_to_the_document() {
    // 250 nested elements split by 65,000 blocks: each element enters
    // the bookkeeping once, not once per block.
    let depth = 250;
    let source = format!(
        "<!DOCTYPE html>\n<html><head></head><body>{}{}{}</body></html>",
        "<span>".repeat(depth),
        "<div></div>".repeat(65_000),
        "</span>".repeat(depth)
    );
    let mut document = Document::new(html::parse(&source).unwrap().dom);
    document.set_viewport(VIEWPORT);
    document.lay_out();
    assert!(document.boxes.split_chain.len() <= depth);
}

#[test]
fn dumping_an_inline_root_looks_at_fragments_in_proportion_to_its_spans() {
    // The fragments looked at in a dump of a root of `count` empty spans
    // with padding, each with a box on its line.
    let visits = |count: usize| {
        let document = laid_out(
            "body { margin: 0; font: 10px Ahem } b { padding: 0 1px }",
            &"<b></b>".repeat(count),
        );
        let before = inline::FRAGMENT_VISITS.with(Cell::get);
        let out = dump::boxes(&document);
        assert_eq!(out.matches("b @ ").count(), count);
        inline::FRAGMENT_VISITS.with(Cell::get) - before
    };
    let small = visits(1_250);
    let large = visits(10_000);
    // Eight times the spans: a little over 8 times the visits with a
    // binary search per query, 64 when every query scans the root.
    assert!(
        large < small * 12,
        "{small} visits for 1,250 spans, {large} for 10,000"
    );
}

#[test]
fn an_absolutely_positioned_element_in_text_gets_a_box_where_it_would_sit_on_the_line() {
    // An inline-level one on its line; a block-level one below it.
    for (inner, at) in [
        (
            "<b id=\"in\" style=\"position: absolute\"></b>",
            [30.0, 0.0],
        ),
        (
            "<i><b id=\"in\" style=\"display: flex; position: fixed\"></b></i>",
            [0.0, 10.0],
        ),
    ] {
        let mut document = laid_out(
            "body { margin: 0; font: 10px Ahem } b { width: 5px; height: 5px }",
            &format!("<div id=\"p\">abc{inner}de</div>"),
        );
        assert!(document.lay_out().is_empty(), "{inner}");
        assert_eq!(
            rect(&document, "in"),
            Some([at[0], at[1], 5.0, 5.0]),
            "{inner}"
        );
        // It does not split the text.
        let kinds = kinds(&document);
        assert_eq!(kinds[2], (BoxKind::InlineRoot, "p".to_owned()), "{inner}");
    }
}

#[test]
fn an_atomic_inline_belongs_to_its_inline_root_and_sits_on_the_baseline() {
    let document = laid_out(
        "body { font: 20px Ahem }",
        "<div id=\"a\"><span><span id=\"b\" style=\"display: inline-block\"></span></span></div>",
    );
    assert_eq!(
        kinds(&document)[2..],
        [
            (BoxKind::InlineRoot, "a".to_owned()),
            (BoxKind::Atomic, "b".to_owned())
        ]
    );
    // The strut of a 20px Ahem line: 16px above the baseline, 4 below.
    assert_eq!(rect(&document, "a"), Some([8.0, 8.0, 784.0, 20.0]));
    assert_eq!(rect(&document, "b"), Some([8.0, 24.0, 0.0, 0.0]));
}

#[test]
fn a_changed_tree_is_boxed_and_laid_out_again() {
    let mut document = laid_out(
        "body { margin: 0 } div { height: 10px }",
        "<div id=\"a\"></div><div id=\"b\"><div id=\"inner\"></div></div><div id=\"c\"></div>",
    );
    let b = document.dom().element_by_id("b").unwrap();
    let inner = document.dom().element_by_id("inner").unwrap();
    assert_eq!(rect(&document, "c"), Some([0.0, 20.0, 800.0, 10.0]));
    document.dom_mut().remove(b);
    // Styling on its own leaves the boxes to the next layout.
    document.update_styles();
    document.lay_out();
    assert_eq!(rect(&document, "c"), Some([0.0, 10.0, 800.0, 10.0]));
    assert_eq!(document.border_box(b), None);
    assert_eq!(document.border_box(inner), None);
    // A new element may take a freed slot; the old ids stay without a box.
    let dom = document.dom_mut();
    let body = dom.body().unwrap();
    let new = dom.create_element("div").unwrap();
    dom.append_child(body, new).unwrap();
    let text = dom.create_text("x").unwrap();
    dom.append_child(body, text).unwrap();
    document.lay_out();
    assert_eq!(
        document.border_box(new),
        Some(Rect {
            x: 0.0,
            y: 20.0,
            width: 800.0,
            height: 10.0
        })
    );
    assert_eq!(document.border_box(b), None);
    assert_eq!(document.border_box(inner), None);
    assert_eq!(
        kinds(&document).last(),
        Some(&(BoxKind::InlineRoot, "-".to_owned()))
    );
}

#[test]
fn the_box_dump_gives_every_text_node_on_a_line_its_box_on_each_line() {
    let document = laid_out(
        "body { margin: 0; font: 10px Ahem } div { width: 30px }",
        "<div>ab cd<b></b></div>",
    );
    assert_eq!(
        dump::boxes(&document),
        "html @ 0 0 800 20\n  head\n  body @ 0 0 800 20\n    div @ 0 0 30 20\n      \"ab cd\" @ 0 0 20 10; 0 10 20 10\n      b @ 20 10 0 10\n"
    );
    let div = document
        .dom()
        .first_child(document.dom().body().unwrap())
        .unwrap();
    assert_eq!(document.text_fragments(div), []);
}

#[test]
fn the_box_dump_gives_every_element_with_a_box_its_rectangle() {
    let document = laid_out(
        "body { margin: 0 } #a { height: 10.5px; margin-left: -0.25px }",
        "<div id=\"a\"></div>",
    );
    assert_eq!(
        dump::boxes(&document),
        "html @ 0 0 800 10.5\n  head\n  body @ 0 0 800 10.5\n    div#a @ -0.25 0 800.25 10.5\n"
    );
}

#[test]
fn margins_collapse_through_an_empty_inline_run_and_a_block_holding_only_one() {
    // Chromium 158 places the blocks so; its boxes for the spans come
    // from inline layout.
    let document = laid_out(
        "body { margin: 0 } #a { height: 10px; margin-bottom: 20px } \
         #b { height: 10px; margin-top: 30px; margin-bottom: 15px } #c { margin: 25px 0 } \
         #d { height: 10px; margin-top: 5px }",
        "<div id=\"a\"></div>\n<span></span>\n<div id=\"b\"></div>\n\
         <div id=\"c\"><span></span></div>\n<div id=\"d\"></div>",
    );
    let body = &kinds(&document)[1..];
    assert_eq!(body[2], (BoxKind::InlineRoot, "-".to_owned()));
    assert_eq!(body[4], (BoxKind::InlineRoot, "c".to_owned()));
    assert_eq!(rect(&document, "a"), Some([0.0, 0.0, 800.0, 10.0]));
    assert_eq!(rect(&document, "b"), Some([0.0, 40.0, 800.0, 10.0]));
    assert_eq!(rect(&document, "c"), Some([0.0, 75.0, 800.0, 0.0]));
    assert_eq!(rect(&document, "d"), Some([0.0, 75.0, 800.0, 10.0]));
}
