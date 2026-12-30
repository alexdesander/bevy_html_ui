//! Text content.

use super::*;
use crate::limits::MAX_DEPTH;

#[test]
fn setting_text_content_replaces_the_children() {
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    let b = element(&mut dom, a, "b");
    let text = dom.create_text("one").unwrap();
    dom.append_child(b, text).unwrap();
    dom.set_text_content(a, "two").unwrap();
    assert!(!dom.contains(b));
    assert_eq!(dom.text_content(a), "two");
    assert_eq!(dom.children(a).count(), 1);
    let child = dom.first_child(a).unwrap();
    dom.set_text_content(child, "three").unwrap();
    assert_eq!(dom.text(child), Some("three"));
    dom.set_text_content(a, "").unwrap();
    assert_eq!(dom.first_child(a), None);
    dom.set_text_content(a, "four").unwrap();
    assert_eq!(dom.text_content(a), "four");
}

#[test]
fn text_content_that_would_break_a_limit_is_refused_without_a_change() {
    let mut dom = Dom::new();
    let mut parent = dom.root();
    for _ in 0..MAX_DEPTH {
        parent = element(&mut dom, parent, "div");
    }
    dom.clear_dirt();
    assert_eq!(dom.set_text_content(parent, "x"), Err(DomError::TooDeep));
    assert_eq!(dom.first_child(parent), None);
    assert!(!dom.is_dirty());

    let mut dom = Dom::new();
    let document = dom.root();
    let root = element(&mut dom, document, "html");
    let empty = element(&mut dom, root, "empty");
    let full = element(&mut dom, root, "full");
    let text = dom.create_text("old").unwrap();
    dom.append_child(full, text).unwrap();
    while dom.create_text("").is_ok() {}
    dom.clear_dirt();
    assert_eq!(
        dom.set_text_content(empty, "x"),
        Err(DomError::TooManyNodes)
    );
    assert!(!dom.is_dirty());
    // Replacing a child needs no room.
    dom.set_text_content(full, "new").unwrap();
    assert_eq!(dom.text_content(full), "new");
}

#[test]
fn clearing_the_text_of_a_childless_element_at_the_depth_limit_succeeds() {
    let mut dom = Dom::new();
    let mut parent = dom.root();
    for _ in 0..MAX_DEPTH {
        parent = element(&mut dom, parent, "div");
    }
    dom.clear_dirt();
    assert_eq!(dom.set_text_content(parent, ""), Ok(()));
    assert!(!dom.is_dirty());
}
