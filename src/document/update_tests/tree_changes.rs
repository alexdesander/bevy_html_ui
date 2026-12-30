//! Nodes that leave the tree, come back or move, and changes that reach
//! siblings or the whole document.

use super::*;
use crate::limits::MAX_NODES;

#[test]
fn ids_of_removed_nodes_are_safe_to_pass_to_every_method() {
    let (mut document, mut fonts, sheets) = thousand_elements();
    let section = section(&document);
    let text = child_at(document.dom(), section, &[3, 0, 0, 0]);
    let p = child_at(document.dom(), section, &[3, 0, 0]);
    let body = document.dom().body().unwrap();
    document.dom_mut().remove(section);
    document.update(&mut fonts.env());
    for node in [section, p, text] {
        let dom = document.dom_mut();
        assert!(!dom.contains(node));
        assert_eq!(
            (
                dom.parent(node),
                dom.first_child(node),
                dom.last_child(node)
            ),
            (None, None, None)
        );
        assert_eq!(
            (dom.next_sibling(node), dom.previous_sibling(node)),
            (None, None)
        );
        assert_eq!(
            dom.children(node).count() + dom.descendants(node).count(),
            0
        );
        assert_eq!(
            (dom.kind(node), dom.tag(node), dom.text(node)),
            (None, None, None)
        );
        assert_eq!(dom.attribute(node, "class"), None);
        assert_eq!(dom.attributes(node).count(), 0);
        assert!(dom.classes(node).is_empty() && !dom.has_class(node, "x"));
        assert_eq!(dom.text_content(node), "");
        assert_eq!(dom.state(node), ElementState::empty());
        assert!(dom.dirt(node).is_empty());
        assert!(dom.set_attribute(node, "a", "b").is_err());
        assert!(dom.remove_attribute(node, "a").is_err());
        assert!(dom.toggle_class(node, "a", true).is_err());
        assert!(dom.add_class(node, "a").is_err() && dom.remove_class(node, "a").is_err());
        assert_eq!(dom.id(node), None);
        let any = crate::css::SelectorList::parse("*").unwrap();
        assert_eq!(dom.query_selector(node, &any), None);
        assert!(dom.query_selector_all(node, &any).is_empty());
        assert!(dom.set_text(node, "a").is_err());
        assert!(dom.set_text_content(node, "a").is_err());
        assert!(dom.set_state(node, ElementState::HOVER, true).is_err());
        assert!(dom.set_style_property(node, "color", "red").is_err());
        assert!(dom.remove_style_property(node, "color").is_err());
        assert!(dom.append_child(node, body).is_err());
        assert!(dom.append_child(body, node).is_err());
        assert!(dom.insert_before(body, node, None).is_err());
        assert!(dom.insert_before(body, body, Some(node)).is_err());
        dom.remove(node);
        assert_eq!(
            (document.style(node), document.border_box(node)),
            (None, None)
        );
        assert!(document.text_fragments(node).is_empty());
    }
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn styles_that_keep_the_order_clips_spaces_and_groups_paint_only_their_boxes_and_the_others_build_whole()
 {
    let css = "body { margin: 0; font: 10px Ahem } .row { display: flex; gap: 2px } \
               .bar { width: 50px; height: 6px; background: rgb(9, 9, 9) } \
               .clip { overflow: hidden; width: 40px; height: 20px } .fade { opacity: 0.5 } \
               .hot { color: rgb(200, 0, 0); background: rgb(0, 0, 90); border: 1px solid lime }";
    let body = "<div class=\"row\"><span id=\"t\">text</span><div id=\"b\" class=\"bar\"></div></div>\
                <div class=\"clip\"><p id=\"c\">in</p></div><div class=\"fade\"><p id=\"f\">f</p></div>";
    let (mut document, mut fonts, sheets) = updated(css, body);
    let id = |document: &Document, id: &str| document.dom().element_by_id(id).unwrap();
    // Each change with the id of its element, and whether only the changed
    // boxes are painted.
    let changes: [(&str, &str, &str, bool); 17] = [
        ("t", "color", "red", true),
        ("t", "background-color", "blue", true),
        ("b", "border", "2px solid red", true),
        ("b", "box-shadow", "1px 1px 2px blue", true),
        ("b", "width", "20px", true),
        ("b", "margin", "0 3px", true),
        ("t", "padding", "0 2px", true),
        ("b", "height", "4px", true),
        ("c", "background-color", "lime", true),
        ("b", "z-index", "2", false),
        ("b", "position", "relative", false),
        ("t", "opacity", "0.5", false),
        ("t", "transform", "translate(1px, 1px)", false),
        ("b", "overflow", "hidden", false),
        ("b", "display", "block", false),
        ("t", "visibility", "hidden", false),
        ("f", "width", "10px", false),
    ];
    for (target, property, value, patched) in changes {
        let node = id(&document, target);
        let revision = document.display_list().revision;
        document
            .dom_mut()
            .set_style_property(node, property, value)
            .unwrap();
        checked_update(&mut document, &mut fonts).unwrap();
        compare(&document, &sheets, &mut fonts).unwrap();
        let change = document.display_list().change.as_ref();
        assert_eq!(
            change.is_some_and(|change| change.from == revision),
            patched,
            "{property}: {value} on #{target}"
        );
        document
            .dom_mut()
            .remove_style_property(node, property)
            .unwrap();
        document.update(&mut fonts.env());
    }
    // A class toggle that sets colors, a background and a border.
    let revision = document.display_list().revision;
    let node = id(&document, "b");
    document.dom_mut().add_class(node, "hot").unwrap();
    checked_update(&mut document, &mut fonts).unwrap();
    compare(&document, &sheets, &mut fonts).unwrap();
    let change = document.display_list().change.as_ref();
    assert!(change.is_some_and(|change| change.from == revision));
}

#[test]
fn a_subtree_that_left_the_tree_is_styled_anew_when_it_comes_back() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem } .b { background-color: rgb(255, 0, 0) } \
         .w { color: rgb(0, 0, 255) }",
        "<div id=\"e\">text <span>more</span></div><p>tail</p>",
    );
    let e = document.dom().element_by_id("e").unwrap();
    let body = document.dom().body().unwrap();
    let dom = document.dom_mut();
    let holder = dom.create_element("div").unwrap();
    dom.append_child(holder, e).unwrap();
    document.update(&mut fonts.env());
    assert_eq!((document.style(e), document.border_box(e)), (None, None));
    compare(&document, &sheets, &mut fonts).unwrap();
    // Neither change leaves dirt the document sees.
    document.dom_mut().add_class(e, "b").unwrap();
    document.dom_mut().add_class(body, "w").unwrap();
    document.update(&mut fonts.env());
    document.dom_mut().append_child(body, e).unwrap();
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn more_removals_between_two_updates_than_the_tree_lists_equal_a_fresh_build() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem } p { color: rgb(0, 0, 255) }",
        "<div id=\"gone\" style=\"width: 5vw\">text <span>more</span></div>\
         <div id=\"away\" style=\"height: 2vh\"><p>out</p></div><p>tail</p>",
    );
    let dom = document.dom_mut();
    let body = dom.body().unwrap();
    let gone = dom.element_by_id("gone").unwrap();
    let away = dom.element_by_id("away").unwrap();
    dom.remove(gone);
    let holder = dom.create_element("div").unwrap();
    dom.append_child(holder, away).unwrap();
    for _ in 0..MAX_NODES {
        let node = dom.create_text("").unwrap();
        dom.remove(node);
    }
    assert!(dom.unlisted());
    document.update(&mut fonts.env());
    // Nothing is kept for the subtree that was removed, nor for the one that
    // was moved out of the tree, although the tree listed neither.
    compare(&document, &sheets, &mut fonts).unwrap();
    assert_eq!(
        (document.style(away), document.border_box(away)),
        (None, None)
    );
    document.dom_mut().append_child(body, away).unwrap();
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn changes_styled_many_times_without_a_layout_stay_bounded_and_equal_a_fresh_build() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem }",
        &"<p>text</p>".repeat(64),
    );
    let dom = document.dom();
    let texts: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.text(node).is_some())
        .collect();
    for round in 0..=MAX_NODES / texts.len() {
        let content = if round % 2 == 0 { "other" } else { "text" };
        for &text in &texts {
            document.dom_mut().set_text(text, content).unwrap();
        }
        document.update_styles();
    }
    assert!(document.sizes().1[3] <= MAX_NODES);
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn a_block_in_an_inline_element_moved_out_of_a_decorated_one_loses_the_decoration() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem } .ul { text-decoration: underline }",
        "<div><span class=\"ul\">a<span id=\"m\">b<div>block</div>c</span></span>\
         <span id=\"v\">d</span></div>",
    );
    let dom = document.dom_mut();
    let (m, v) = (
        dom.element_by_id("m").unwrap(),
        dom.element_by_id("v").unwrap(),
    );
    // The block is as deep as before, so its box could be taken over.
    dom.append_child(v, m).unwrap();
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn an_element_that_stops_or_starts_being_empty_styles_its_later_siblings_again() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem } div:empty + p { color: rgb(255, 0, 0) }",
        "<div id=\"e\"></div><p>tail</p>",
    );
    let e = document.dom().element_by_id("e").unwrap();
    let dom = document.dom_mut();
    let child = dom.create_element("span").unwrap();
    dom.append_child(e, child).unwrap();
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
    document.dom_mut().remove(child);
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn a_text_change_styles_elements_again_only_with_empty_in_a_sheet() {
    for (pseudo, styled) in [(":first-child", false), (":empty", true)] {
        let (mut document, mut fonts, sheets) = updated(
            &format!("body {{ margin: 0; font: 10px Ahem }} p{pseudo} {{ color: rgb(255, 0, 0) }}"),
            "<p id=\"p\">text</p><p>tail</p>",
        );
        let dom = document.dom_mut();
        let text = dom.first_child(dom.element_by_id("p").unwrap()).unwrap();
        dom.set_text(text, "").unwrap();
        let (work, _) = update(&mut document, &mut fonts);
        assert_eq!(work.styled > 0, styled, "{pseudo}");
        compare(&document, &sheets, &mut fonts).unwrap();
    }
}

#[test]
fn changes_of_the_root_element_and_the_body_equal_fresh_builds() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem } .big { font-size: 20px } \
         p { width: 2rem; padding: 1rem } .bg { background-color: rgb(1, 2, 3) } \
         .gone { display: none } .flex { display: flex } .abs { position: absolute }",
        "<div><p>text</p></div><p>tail</p>",
    );
    let dom = document.dom();
    let html = dom.document_element().unwrap();
    let body = dom.body().unwrap();
    for node in [html, body] {
        for class in ["big", "bg", "flex", "gone", "abs"] {
            for on in [true, false] {
                let boxed = document.work().boxed;
                document.dom_mut().toggle_class(node, class, on).unwrap();
                document.update(&mut fonts.env());
                // A tree of boxes that is built whole counts its boxes like one
                // that is changed.
                assert!(document.work().boxed - boxed < 100);
                compare(&document, &sheets, &mut fonts)
                    .unwrap_or_else(|error| panic!("{class} {on}: {error}"));
            }
        }
    }
}

#[test]
fn a_document_whose_body_and_root_element_are_replaced_equals_fresh_builds() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem } p { color: rgb(9, 0, 0) }",
        "<p>text</p>",
    );
    let dom = document.dom_mut();
    let (root, html, body) = (
        dom.root(),
        dom.document_element().unwrap(),
        dom.body().unwrap(),
    );
    dom.remove(body);
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
    document.dom_mut().remove(html);
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
    let dom = document.dom_mut();
    let mut parent = root;
    for tag in ["html", "body", "p"] {
        let element = dom.create_element(tag).unwrap();
        dom.append_child(parent, element).unwrap();
        parent = element;
    }
    dom.set_text_content(parent, "new text").unwrap();
    document.update(&mut fonts.env());
    compare(&document, &sheets, &mut fonts).unwrap();
}
