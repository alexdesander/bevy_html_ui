//! Extreme sizes, deep nesting, and the limits of the stack and of the layout
//! steps.

use super::*;
use crate::{
    NodeId, StyleDiagnostic, StyleOrigin, dump, html,
    limits::{MAX_BOX_DEPTH, MAX_DEPTH, MAX_LAYOUT_STEPS, MAX_NODES},
    test_support::sheet,
};

#[test]
fn extreme_font_sizes_line_heights_and_spacings_lay_out_to_finite_rectangles() {
    for css in [
        "p { font-size: 1e30px; line-height: 1e30px }",
        "p { font-size: 1e30px; line-height: 1e30 }",
        "p { font-size: 0; line-height: 0 } i { width: 1e30px }",
        "p { letter-spacing: -1e30px; word-spacing: 1e30px; text-align: justify }",
        "p { letter-spacing: 1e30px; word-spacing: -1e30px; text-align: center }",
        "p { white-space: pre-wrap; letter-spacing: -1e9px; width: 1px }",
        "b { padding: 0 1e30px; margin: 0 -1e30px; border: 1e9px solid }",
        "i { margin: -1e30px; vertical-align: middle } p { line-height: 1e9px }",
    ] {
        let document = laid_out(
            &format!("body {{ font: 10px Ahem }} i {{ display: inline-block }} {css}"),
            "<p>aa bb <b>cc dd</b> ee<i>x y</i>\n ff<br> gg</p>",
        );
        assert_finite(&document, &format!("`{css}`"));
    }
}

/// `depth` elements nested in the body, of classes `odd` and `even` by
/// their depth, styled by `css`; the innermost has the id `inner`.
fn nested(depth: usize, css: &str) -> Document {
    let source = "<!DOCTYPE html>\n<html><head></head><body></body></html>";
    let mut dom = html::parse(source).unwrap().dom;
    let mut parent = dom.body().unwrap();
    for level in 0..depth {
        let Ok(child) = dom.create_element("div") else {
            break;
        };
        if dom.append_child(parent, child).is_err() {
            break;
        }
        let class = if level % 2 == 0 { "even" } else { "odd" };
        dom.add_class(child, class).unwrap();
        parent = child;
    }
    dom.set_attribute(parent, "id", "inner").unwrap();
    let mut document = Document::new(dom);
    document.set_sheets(vec![sheet(css)]);
    document.set_viewport(VIEWPORT);
    document
}

/// The stack size tests run with in debug builds.
const TEST_STACK: usize = 2 << 20;

/// The diagnostics of laying `document` out, on a thread with the test
/// stack.
fn stack_used_diagnostics(document: &mut Document) -> Vec<StyleDiagnostic> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(TEST_STACK)
            .spawn_scoped(scope, || document.lay_out())
            .unwrap()
            .join()
            .unwrap()
    })
}

/// Lays out `document` on a thread with the test stack and returns how
/// many bytes of stack layout used.
fn stack_used(mut document: Document) -> (Document, usize) {
    std::thread::Builder::new()
        .stack_size(TEST_STACK)
        .spawn(move || {
            let marker = 0u8;
            let top = std::ptr::addr_of!(marker).addr();
            document.lay_out();
            let low = STACK_LOW.with(Cell::get);
            (document, top.saturating_sub(low))
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn nesting_to_the_depth_limit_gives_boxes_down_to_the_box_depth_limit_within_half_the_stack() {
    // Inline-blocks are the deepest per level in a debug build, then
    // blocks.
    for css in [
        "div { padding: 1px }",
        "div { display: flex; padding: 1px }",
        "div { display: inline-block; padding: 1px }",
        ".odd { display: inline-flex } .even { display: inline-block } div { padding: 1px }",
        ".odd { display: flex; flex-wrap: wrap } div { padding: 1px }",
        "div { position: relative } .odd { position: absolute; left: 1px; top: 1px; width: 90%; height: 90% } \
         .even { display: flex }",
        ".odd { display: inline; position: relative; padding: 1px } \
         .even { position: absolute; left: 1px; top: 1px }",
    ] {
        let mut document = nested(MAX_DEPTH, css);
        let diagnostics = document.update_styles();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let (mut document, used) = stack_used(document);
        println!(
            "`{css}`: {used} bytes of stack for {MAX_BOX_DEPTH} levels, {} per level",
            used / MAX_BOX_DEPTH
        );
        assert!(used * 2 <= TEST_STACK, "`{css}`: {used} bytes");
        let dom = document.dom();
        let depth =
            |node: NodeId| std::iter::successors(Some(node), |&node| dom.parent(node)).count() - 1;
        // The depth layout counts: atomic inlines around a node count
        // twice.
        let atomic = |node: NodeId| {
            document.boxes.boxes.iter().any(|layout_box| {
                layout_box.node == Some(node.into()) && layout_box.kind == BoxKind::Atomic
            })
        };
        let box_depth = |node: NodeId| {
            depth(node)
                + std::iter::successors(dom.parent(node), |&node| dom.parent(node))
                    .filter(|&node| atomic(node))
                    .count()
        };
        let inner = dom.element_by_id("inner").unwrap();
        assert_eq!(depth(inner), MAX_DEPTH);
        assert_eq!(document.border_box(inner), None);
        for node in dom
            .descendants(dom.root())
            .filter(|&node| dom.tag(node) == Some("div"))
        {
            let boxed = document.border_box(node).is_some();
            assert_eq!(
                boxed,
                box_depth(node) <= MAX_BOX_DEPTH,
                "`{css}`: depth {}",
                box_depth(node)
            );
        }
        // Said once, in the layout that left the boxes out.
        document.set_viewport(Viewport {
            width: 10.0,
            ..VIEWPORT
        });
        assert!(document.lay_out().is_empty());
    }
    let mut document = nested(MAX_DEPTH, "");
    let diagnostics = stack_used_diagnostics(&mut document);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].origin, StyleOrigin::Document);
    assert_eq!(
        diagnostics[0].diagnostic.to_string(),
        format!(
            "1:1: elements nested deeper than {MAX_BOX_DEPTH} levels (inline-block and inline-flex boxes counting as two) get no box"
        )
    );
}

#[test]
fn nested_inline_blocks_holding_text_lay_out_within_a_third_of_the_stack() {
    // Every level puts inline layout between a box and its child: text
    // on both sides of the next inline-block.
    let mut document = nested(MAX_DEPTH, "div { display: inline-block; padding: 1px }");
    let dom = document.dom_mut();
    let divs: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node) == Some("div"))
        .collect();
    // The innermost div is at the depth limit: its children would be
    // past it.
    for &div in &divs[..divs.len() - 1] {
        let text = dom.create_text("ab ").unwrap();
        dom.insert_before(div, text, dom.first_child(div)).unwrap();
        let text = dom.create_text(" cd").unwrap();
        dom.append_child(div, text).unwrap();
    }
    let (document, used) = stack_used(document);
    println!("{used} bytes of stack for {MAX_BOX_DEPTH} levels with text");
    // A third of the half the other tests allow stays free.
    assert!(used * 3 <= TEST_STACK, "{used} bytes");
    let dom = document.dom();
    let inner = dom.element_by_id("inner").unwrap();
    let boxed = std::iter::successors(Some(inner), |&node| dom.parent(node))
        .filter(|&node| document.border_box(node).is_some())
        .count();
    // html, body and the divs down to the box depth limit, each div
    // inside another counting as two levels.
    assert_eq!(boxed, 2 + (MAX_BOX_DEPTH - 1) / 2);
}

#[test]
fn nested_atomic_inlines_holding_text_take_work_in_proportion_to_their_depth() {
    // Atomic inlines nested `depth` times in text and spans: inside
    // padded spans, and inline-flex boxes taking turns with
    // inline-blocks; the boxes laid out.
    for (css, level) in [
        (
            "i { display: inline-block } span { padding: 0 1px }",
            "<i>ab <span>",
        ),
        (
            ".f { display: inline-flex } .b { display: inline-block }",
            "<i class=\"f\">ab <span><i class=\"b\">ab <span>",
        ),
    ] {
        let work = |depth: usize| {
            let levels = depth / level.matches("<i").count();
            let body = format!(
                "{}x{}",
                level.repeat(levels),
                "</span> cd</i>".repeat(depth)
            );
            laid_out(css, &body).work().laid_out
        };
        let (shallow, deep) = (work(8), work(16));
        // Twice the depth: about 4 times the work if quadratic.
        assert!(
            deep < shallow * 8,
            "`{css}`: {shallow} boxes laid out at depth 8, {deep} at depth 16"
        );
    }
}

#[test]
fn running_out_of_layout_steps_leaves_the_remaining_boxes_at_zero_size_and_says_so_once() {
    let body = "<div>ab <i style=\"display: inline-block\">cd</i></div>".repeat(40);
    let mut document = new_document(
        "body { font: 10px Ahem } div { display: flex; padding: 1px }",
        &body,
        VIEWPORT,
    );
    // The border boxes of the first and the last `i`.
    let ends = |document: &Document| {
        let dom = document.dom();
        let mut boxes = dom
            .descendants(dom.root())
            .filter(|&node| dom.tag(node) == Some("i"))
            .map(|node| document.border_box(node).unwrap());
        let first = boxes.next().unwrap();
        (first, boxes.last().unwrap())
    };
    LAYOUT_BUDGET.with(|budget| budget.set(Some(20)));
    let diagnostics = document.lay_out();
    let (first, last) = ends(&document);
    document.set_viewport(Viewport {
        width: 400.0,
        ..VIEWPORT
    });
    let again = document.lay_out();
    LAYOUT_BUDGET.with(|budget| budget.set(None));
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].origin, StyleOrigin::Document);
    assert_eq!(
        diagnostics[0].diagnostic.to_string(),
        format!("1:1: layout computed {MAX_LAYOUT_STEPS} boxes: the remaining boxes get zero size")
    );
    // Not said again in the next layout, which ran out too.
    assert!(again.is_empty(), "{again:?}");
    assert!(document.boxes.out_of_steps);
    assert_eq!(document.work().laid_out, 40);
    assert!(first.width > 0.0, "{first:?}");
    assert_eq!((last.width, last.height), (0.0, 0.0));
    // With the full budget everything gets its size.
    document.set_viewport(VIEWPORT);
    assert!(document.lay_out().is_empty());
    assert!(!document.boxes.out_of_steps);
    assert_eq!(ends(&document).1.width, first.width);
}

#[test]
fn atomic_inlines_nested_past_the_box_depth_limit_take_work_in_proportion_to_their_depth() {
    // Shapes that could take exponential time, 40 and 64 levels deep: the
    // atomic inlines past the box depth limit get no box.
    for (css, level) in [
        (
            "i { display: inline-block } span { padding: 0 1px }",
            "<i>ab <span>",
        ),
        (
            ".f { display: inline-flex } .b { display: inline-block }",
            "<i class=\"f\">ab <span><i class=\"b\">ab <span>",
        ),
    ] {
        let body = |depth: usize| {
            let levels = depth / level.matches("<i").count();
            format!(
                "{}x{}",
                level.repeat(levels),
                "</span> cd</i>".repeat(depth)
            )
        };
        let shallow = laid_out(css, &body(16)).work().laid_out;
        let mut counts = Vec::new();
        for depth in [40, 64] {
            let document = laid_out(css, &body(depth));
            let deep = document.work().laid_out;
            // The boxes stop at the depth limit, about 21 levels: under
            // twice the work of 16 levels if quadratic.
            assert!(
                deep < shallow * 8,
                "`{css}`: {shallow} boxes laid out at depth 16, {deep} at depth {depth}"
            );
            let dom = document.dom();
            let boxed = dom
                .descendants(dom.root())
                .filter(|&node| dom.tag(node) == Some("i"))
                .filter_map(|node| document.border_box(node))
                .collect::<Vec<Rect>>();
            assert!(boxed.len() > 16, "`{css}` at {depth}: {}", boxed.len());
            assert!(boxed.iter().all(|rect| rect.width > 0.0), "{boxed:?}");
            counts.push(boxed.len());
        }
        // Both reach the box depth limit.
        assert_eq!(counts[0], counts[1], "`{css}`");
    }
}

#[test]
fn every_layout_budget_too_small_ends_layout_with_finite_boxes_and_one_diagnostic() {
    // Each kind of box layout steps can run out in: flex items, inline
    // roots, atomic inlines measured at several widths, absolute boxes
    // in text and against a relative inline element, tabs.
    let body = "<div class=\"f\"><p>ab <i>cd <b>ef</b></i> <u>gh</u></p><p>x</p></div>\
        <div>ab <em>cd <a>abs</a></em> <i>ef</i><s>a\tb</s> <a>gh</a></div>"
        .repeat(3);
    let css = "body { font: 10px Ahem } .f { display: flex; width: 90px } \
        i { display: inline-block } u { display: inline-flex } \
        em { position: relative; padding: 0 2px } a { position: absolute } \
        s { white-space: pre }";
    let new = || new_document(css, &body, VIEWPORT);
    let mut full = new();
    assert!(full.lay_out().is_empty());
    let needed = full.work().laid_out;
    let expected =
        format!("1:1: layout computed {MAX_LAYOUT_STEPS} boxes: the remaining boxes get zero size");
    for budget in 0..needed {
        let mut document = new();
        LAYOUT_BUDGET.with(|cell| cell.set(Some(budget)));
        let diagnostics = document.lay_out();
        LAYOUT_BUDGET.with(|cell| cell.set(None));
        let said: Vec<String> = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.diagnostic.to_string())
            .collect();
        assert_eq!(said, std::slice::from_ref(&expected), "budget {budget}");
        assert!(document.boxes.out_of_steps, "budget {budget}");
        assert_eq!(document.work().laid_out, budget);
        assert_finite(&document, &format!("budget {budget}"));
        assert!(!dump::boxes(&document).is_empty());
    }
}

#[test]
fn tabs_with_extreme_sizes_and_spacings_lay_out_to_finite_rectangles() {
    for css in [
        "p { font-size: 1e30px }",
        "p { font-size: 1e-30px } b { font-size: 1e30px }",
        "p { letter-spacing: 1e30px }",
        "p { letter-spacing: -1e30px; word-spacing: 1e30px }",
        "p { word-spacing: -1e9px; text-align: right }",
        "p { width: 1px; text-align: center } i { width: 1e30px }",
        "b { padding: 0 1e30px; margin-left: -1e30px }",
        "p { font-size: 0 } b { font-size: 10px }",
    ] {
        for white_space in ["pre", "pre-wrap"] {
            let document = laid_out(
                &format!(
                    "body {{ font: 10px Ahem }} i {{ display: inline-block }} \
                     p {{ white-space: {white_space} }} {css}"
                ),
                "<p>a\tb <b>\tc\t\td</b>\t<i>x\ty</i>\t\ne<br>\tf\t</p>",
            );
            assert_finite(&document, &format!("`{css}` {white_space}"));
        }
    }
}

#[test]
fn a_smaller_document_lays_out_within_a_budget_a_larger_one_ran_out_of() {
    let body = "<div>ab <i style=\"display: inline-block\">cd</i></div>".repeat(40);
    let mut document = new_document("body { font: 10px Ahem }", &body, VIEWPORT);
    LAYOUT_BUDGET.with(|budget| budget.set(Some(30)));
    let first = document.lay_out();
    let dom = document.dom_mut();
    let body = dom
        .descendants(dom.root())
        .find(|&node| dom.tag(node) == Some("body"))
        .unwrap();
    let divs: Vec<NodeId> = dom.children(body).collect();
    for &div in &divs[2..] {
        dom.remove(div);
    }
    let second = document.lay_out();
    LAYOUT_BUDGET.with(|budget| budget.set(None));
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(second.is_empty(), "{second:?}");
    assert!(!document.boxes.out_of_steps);
    let dom = document.dom();
    let atomics: Vec<Rect> = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node) == Some("i"))
        .map(|node| document.border_box(node).unwrap())
        .collect();
    assert_eq!(atomics.len(), 2);
    for rect in atomics {
        assert_eq!((rect.width, rect.height), (20.0, 10.0), "{rect:?}");
    }
}

#[test]
fn a_document_of_the_most_nodes_lays_out_within_the_layout_steps() {
    // Rows of a label and a paragraph in flex containers: five nodes
    // per row, the document's most nodes in all.
    let rows = (MAX_NODES - 16) / 5;
    let document = laid_out(
        "body { font: 10px Ahem } .row { display: flex; gap: 4px } p { margin: 0; flex: 1 }",
        &"<div class=\"row\"><b>label</b><p>some text in a row</p></div>".repeat(rows),
    );
    let work = document.work().laid_out;
    println!("{work} boxes laid out for {rows} rows");
    assert!(work < MAX_LAYOUT_STEPS / 8, "{work}");
    let dom = document.dom();
    let last = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node) == Some("p"))
        .last()
        .unwrap();
    assert!(document.border_box(last).unwrap().height > 0.0);
}
