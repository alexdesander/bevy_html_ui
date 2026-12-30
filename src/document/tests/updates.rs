//! What a second styling does after a change.

use super::*;

#[test]
fn an_unchanged_document_styles_nothing_and_a_change_styles_it_again() {
    let (mut document, _) = styled("p { color: red }", "<p id=\"a\"></p>");
    let styled = document.work().styled;
    assert_eq!(styled, 4);
    assert!(document.update_styles().is_empty());
    document.dom_mut();
    document.set_viewport(VIEWPORT);
    document.update_styles();
    assert_eq!(document.work().styled, styled);

    // A new class styles the element and its subtree again. New sheets style
    // every element.
    let a = document.dom().element_by_id("a").unwrap();
    document.dom_mut().add_class(a, "x").unwrap();
    document.update_styles();
    assert_eq!(document.work().styled, styled + 1);
    document.set_sheets(vec![sheet(".x { color: blue }")]);
    document.update_styles();
    assert_eq!(document.work().styled, 2 * styled + 1);
    assert_eq!(value(&document, "a", "color"), "rgb(0, 0, 255)");
}

#[test]
fn only_elements_have_styles_and_removed_ones_lose_theirs() {
    let (mut document, _) = styled("", "<p id=\"a\">text</p>");
    let a = document.dom().element_by_id("a").unwrap();
    let text = document.dom().first_child(a).unwrap();
    assert!(document.style(a).is_some());
    assert!(document.style(text).is_none());
    assert!(document.style(document.dom().root()).is_none());
    document.dom_mut().remove(a);
    document.update_styles();
    assert!(document.style(a).is_none());
    assert_eq!(document.styles.len(), 3);
}

#[test]
fn a_new_element_in_a_removed_ones_slot_does_not_answer_for_it() {
    let (mut document, _) = styled("#b { padding-left: 3px }", "<p id=\"a\"></p>");
    let a = document.dom().element_by_id("a").unwrap();
    let body = document.dom().body().unwrap();
    document.dom_mut().remove(a);
    let b = document.dom_mut().create_element("p").unwrap();
    document.dom_mut().set_attribute(b, "id", "b").unwrap();
    document.dom_mut().append_child(body, b).unwrap();
    document.update_styles();
    assert_eq!(b.index(), a.index());
    assert!(document.style(a).is_none());
    assert_eq!(value(&document, "b", "padding-left"), "3px");
}

#[test]
fn an_id_of_one_tree_names_nothing_in_another_built_from_the_same_source() {
    use crate::{
        DomError,
        test_support::{LayOut, new_document},
    };
    let body = "<p id=\"a\">text</p>";
    let mut a = new_document("", body, VIEWPORT);
    let mut b = new_document("", body, VIEWPORT);
    a.lay_out();
    b.lay_out();
    let p = a.dom().element_by_id("a").unwrap();
    let text = a.dom().first_child(p).unwrap();
    assert!(b.dom().element_by_id("a").is_some());
    assert!(a.style(p).is_some() && a.border_box(p).is_some());
    assert!(!a.text_fragments(text).is_empty());

    assert!(!b.dom().contains(p) && !b.dom().contains(a.dom().root()));
    assert_eq!(b.dom().tag(p), None);
    assert_eq!(b.dom().children(a.dom().root()).count(), 0);
    assert!(b.style(p).is_none());
    assert!(b.border_box(p).is_none());
    assert!(b.text_fragments(text).is_empty());
    let dom = b.dom_mut();
    assert_eq!(dom.set_attribute(p, "x", "y"), Err(DomError::NoSuchNode));
    assert_eq!(dom.set_text(text, "y"), Err(DomError::NoSuchNode));
    assert_eq!(dom.set_text_content(p, "y"), Err(DomError::NoSuchNode));
    assert!(dom.set_style_property(p, "color", "red").is_err());
    let loose = dom.create_element("div").unwrap();
    assert_eq!(dom.append_child(p, loose), Err(DomError::NoSuchNode));
    dom.remove(p);
    assert!(!dom.is_dirty());
    // A clone is the same tree.
    assert_eq!(a.dom().clone().tag(p), Some("p"));
}

#[test]
fn a_change_of_scale_alone_styles_again_and_snaps_borders_to_its_pixels() {
    let (mut document, _) = styled(
        "#a { border: 0.5px solid; border-left-width: 1.75px; padding-left: 0.5px }",
        "<p id=\"a\"></p>",
    );
    assert_eq!(value(&document, "a", "border-top-width"), "1px");
    assert_eq!(value(&document, "a", "border-left-width"), "1px");
    let styled = document.work().styled;
    document.set_viewport(Viewport {
        scale: 2.0,
        ..VIEWPORT
    });
    document.update_styles();
    assert_eq!(document.work().styled, 2 * styled);
    assert_eq!(value(&document, "a", "border-top-width"), "0.5px");
    assert_eq!(value(&document, "a", "border-left-width"), "1.5px");
    assert_eq!(value(&document, "a", "padding-left"), "0.5px");
}

#[test]
fn a_removed_style_attribute_and_a_changed_state_take_effect_at_the_next_update() {
    let (mut document, _) = styled(
        "#a:hover { color: rgb(1, 0, 0) }",
        "<p id=\"a\" style=\"padding-left: 3px\"></p>",
    );
    let a = document.dom().element_by_id("a").unwrap();
    assert_eq!(value(&document, "a", "padding-left"), "3px");
    document.dom_mut().remove_attribute(a, "style").unwrap();
    document
        .dom_mut()
        .set_state(a, crate::ElementState::HOVER, true)
        .unwrap();
    document.update_styles();
    assert_eq!(value(&document, "a", "padding-left"), "0px");
    assert_eq!(value(&document, "a", "color"), "rgb(1, 0, 0)");
}
