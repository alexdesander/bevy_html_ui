//! Single changes of texts, classes and attributes in a document of a thousand
//! elements, and the work that they cost.

use super::*;

/// The box `id` and all boxes around it, up to the root.
fn chain(document: &Document, id: BoxId) -> Vec<BoxId> {
    std::iter::successors(Some(id), |&id| document.boxes.get(id).parent).collect()
}

/// The box `id` and all boxes in it.
fn subtree(document: &Document, id: BoxId) -> Vec<BoxId> {
    let mut found = vec![id];
    let mut next = 0;
    while let Some(&id) = found.get(next) {
        found.extend(&document.boxes.get(id).children);
        next += 1;
    }
    found
}

#[test]
fn a_changed_text_shapes_its_inline_root_lays_out_only_its_ancestors_and_styles_nothing() {
    let (mut document, mut fonts, sheets) = thousand_elements();
    let section = section(&document);
    let text = child_at(document.dom(), section, &[3, 0, 0, 0]);
    document
        .dom_mut()
        .set_text(text, "other deep text")
        .unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!(
        (work.styled, work.boxed, work.shaped, work.painted),
        (0, 0, 1, 1)
    );
    let root = document.boxes.inline_roots(text)[0];
    let ancestors = chain(&document, root);
    assert!(!computed.is_empty());
    assert!(
        computed.iter().all(|id| ancestors.contains(id)),
        "{computed:?} beyond {ancestors:?}"
    );
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn a_changed_text_that_keeps_its_inline_roots_size_lays_out_no_ancestor_and_paints_its_root_again()
{
    let (mut document, mut fonts, sheets) = thousand_elements();
    let text = child_at(document.dom(), section(&document), &[3, 0, 0, 0]);
    let root = document.boxes.inline_roots(text)[0];
    let revision = document.display_list().revision;
    document.dom_mut().set_text(text, "text deep").unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!((work.shaped, work.laid_out, work.painted), (1, 1, 1));
    assert_eq!(computed, [root]);
    let list = document.display_list();
    let change = list.change.as_ref().expect("painted in part");
    assert_eq!(change.from, revision);
    assert_eq!(list.revision, revision + 1);
    assert!(change.splices.is_empty(), "{change:?}");
    assert!(change.texts.iter().all(|key| key.root == root) && !change.texts.is_empty());
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn a_changed_text_that_changes_its_inline_roots_size_lays_out_its_ancestors() {
    let (mut document, mut fonts, sheets) = thousand_elements();
    let text = child_at(document.dom(), section(&document), &[3, 0, 0, 0]);
    let root = document.boxes.inline_roots(text)[0];
    document
        .dom_mut()
        .set_text(text, &"deep text ".repeat(100))
        .unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!((work.shaped, work.painted), (1, 1));
    let ancestors = chain(&document, root);
    assert!(
        ancestors.iter().all(|id| computed.contains(id)),
        "{computed:?} without all of {ancestors:?}"
    );
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn a_text_that_widens_a_box_translated_by_a_percentage_of_no_width_paints_it_moved() {
    let (mut document, mut fonts, _) = updated(
        "body { margin: 0; font: 10px Ahem } .flex { display: flex } \
         .t { transform: translateX(50%); background-color: rgb(1, 2, 3) }",
        "<div class=\"flex\"><div class=\"t\">\u{200B}</div></div>",
    );
    let dom = document.dom();
    let text = dom
        .descendants(dom.root())
        .find(|&node| dom.text(node) == Some("\u{200B}"))
        .unwrap();
    document.dom_mut().set_text(text, "abc").unwrap();
    checked_update(&mut document, &mut fonts).unwrap();
}

#[test]
fn setting_the_text_content_an_element_already_holds_does_no_work() {
    let (mut document, mut fonts, _) = thousand_elements();
    let section = section(&document);
    let element = child_at(document.dom(), section, &[3, 0, 0]);
    let text = document.dom().first_child(element).unwrap();
    let same = document.dom().text(text).unwrap().to_owned();
    let revision = document.display_list().revision;
    document.dom_mut().set_text_content(element, &same).unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!(work, Work::default());
    assert!(computed.is_empty());
    assert_eq!(document.display_list().revision, revision);
    assert_eq!(document.dom().first_child(element), Some(text));
}

#[test]
fn setting_the_text_content_of_a_text_node_to_its_own_text_does_no_work() {
    let (mut document, mut fonts, _) = thousand_elements();
    let section = section(&document);
    let text = child_at(document.dom(), section, &[3, 0, 0, 0]);
    let same = document.dom().text(text).unwrap().to_owned();
    let revision = document.display_list().revision;
    document.dom_mut().set_text_content(text, &same).unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!(work, Work::default());
    assert!(computed.is_empty());
    assert_eq!(document.display_list().revision, revision);
}

#[test]
fn setting_the_text_content_an_only_child_element_holds_replaces_that_element() {
    let (mut document, mut fonts, sheets) = thousand_elements();
    let section = section(&document);
    let inner = child_at(document.dom(), section, &[3, 0]);
    let paragraph = child_at(document.dom(), inner, &[0]);
    let same = document.dom().text_content(inner);
    assert_eq!(document.dom().children(inner).count(), 1);
    document.dom_mut().set_text_content(inner, &same).unwrap();
    let dom = document.dom();
    assert!(!dom.contains(paragraph));
    let child = dom.first_child(inner).unwrap();
    assert_eq!(dom.text(child), Some(same.as_str()));
    let (work, _) = update(&mut document, &mut fonts);
    assert!(work.laid_out > 0);
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn a_class_that_changes_only_the_color_styles_the_subtree_lays_out_nothing_and_paints_once() {
    let (mut document, mut fonts, sheets) = thousand_elements();
    let section = section(&document);
    let subtree_elements = 1 + document
        .dom()
        .descendants(section)
        .filter(|&node| document.dom().tag(node).is_some())
        .count() as u64;
    let revision = document.display_list().revision;
    document.dom_mut().add_class(section, "hot").unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!(work.styled, subtree_elements);
    assert_eq!(
        (work.boxed, work.laid_out, work.shaped, work.painted),
        (0, 0, 0, 1)
    );
    assert!(computed.is_empty());
    assert_ne!(document.display_list().revision, revision);
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn display_none_rebuilds_only_the_boxes_of_the_subtree_it_hides_or_shows() {
    let (mut document, mut fonts, sheets) = thousand_elements();
    let section = section(&document);
    let wrap = child_at(document.dom(), section, &[3]);
    let wrap_box = document.boxes.box_of(wrap).unwrap();
    let hidden_boxes = subtree(&document, wrap_box).len() as u64;
    assert_eq!(hidden_boxes, 3);
    document.dom_mut().add_class(wrap, "gone").unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!(work.boxed, 0);
    let section_box = document.boxes.box_of(section).unwrap();
    let around = chain(&document, section_box);
    assert!(
        computed.iter().all(|id| around.contains(id)),
        "{computed:?} beyond {around:?}"
    );
    assert_eq!(document.border_box(wrap), None);
    compare(&document, &sheets, &mut fonts).unwrap();

    document.dom_mut().remove_class(wrap, "gone").unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!(work.boxed, hidden_boxes);
    let wrap_box = document.boxes.box_of(wrap).unwrap();
    let mut allowed = around.clone();
    allowed.extend(subtree(&document, wrap_box));
    assert!(
        computed.iter().all(|id| allowed.contains(id)),
        "{computed:?} beyond {allowed:?}"
    );
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn an_attribute_no_selector_tests_and_an_update_without_a_change_do_no_work() {
    let (mut document, mut fonts, _) = thousand_elements();
    let revision = document.display_list().revision;
    let (work, _) = update(&mut document, &mut fonts);
    assert_eq!(work, Work::default());
    let section = section(&document);
    document
        .dom_mut()
        .set_attribute(section, "title", "x")
        .unwrap();
    let (work, computed) = update(&mut document, &mut fonts);
    assert_eq!(work, Work::default());
    assert!(computed.is_empty());
    assert_eq!(document.display_list().revision, revision);
}
