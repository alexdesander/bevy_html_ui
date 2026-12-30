//! Attributes, ids and classes.

use super::*;
use crate::limits::MAX_ATTRIBUTES;

#[test]
fn id_follows_the_attribute_when_earlier_attributes_are_removed() {
    let mut dom = Dom::new();
    let node = dom.create_element("div").unwrap();
    dom.set_attribute(node, "title", "first").unwrap();
    dom.set_attribute(node, "id", "old").unwrap();
    dom.set_attribute(node, "class", "last").unwrap();
    dom.remove_attribute(node, "title").unwrap();
    assert_eq!(dom.id(node), Some("old"));
    dom.set_attribute(node, "ID", "new").unwrap();
    assert_eq!(dom.id(node), Some("new"));
    dom.remove_attribute(node, "Id").unwrap();
    assert_eq!(dom.id(node), None);
}

#[test]
fn id_stays_when_later_attributes_go_and_works_in_the_last_slot_and_in_forks() {
    let mut dom = Dom::new();
    let node = dom.create_element("div").unwrap();
    dom.append_child(dom.root(), node).unwrap();
    for i in 0..MAX_ATTRIBUTES - 1 {
        dom.set_attribute(node, &format!("data-{i}"), "v").unwrap();
    }
    dom.set_attribute(node, "id", "last").unwrap();
    assert_eq!(dom.id(node), Some("last"));
    dom.remove_attribute(node, "data-0").unwrap();
    dom.remove_attribute(node, &format!("data-{}", MAX_ATTRIBUTES - 2))
        .unwrap();
    assert_eq!(dom.id(node), Some("last"));
    dom.set_attribute(node, "class", "after").unwrap();
    dom.remove_attribute(node, "class").unwrap();
    assert_eq!(dom.id(node), Some("last"));
    let fork = dom.clone();
    assert_eq!(fork.id(node), Some("last"));
    assert_eq!(fork.element_by_id("last"), Some(node));
    dom.set_attribute(node, "id", "").unwrap();
    assert_eq!(dom.id(node), Some(""));
    assert_eq!(fork.id(node), Some("last"));
    let text = dom.create_text("t").unwrap();
    assert_eq!(dom.id(text), None);
}

#[test]
fn attributes_and_classes_stay_in_step() {
    let mut dom = Dom::new();
    let root = dom.root();
    let node = element(&mut dom, root, "div");
    dom.set_attribute(node, "ID", "main").unwrap();
    dom.set_attribute(node, "class", " a  b a ").unwrap();
    dom.set_attribute(node, "data-x", "1").unwrap();
    assert_eq!(dom.id(node), Some("main"));
    assert_eq!(dom.element_by_id("main"), Some(node));
    assert_eq!(dom.element_by_id(""), None);
    assert_eq!(dom.classes(node), ["a", "b"]);
    dom.add_class(node, "c").unwrap();
    dom.remove_class(node, "a").unwrap();
    dom.toggle_class(node, "d", true).unwrap();
    dom.toggle_class(node, "b", false).unwrap();
    dom.remove_class(node, "absent").unwrap();
    assert_eq!(dom.classes(node), ["c", "d"]);
    assert!(dom.has_class(node, "d") && !dom.has_class(node, "a"));
    assert_eq!(dom.attribute(node, "class"), Some("c d"));
    assert_eq!(
        dom.attributes(node).collect::<Vec<_>>(),
        [("id", "main"), ("class", "c d"), ("data-x", "1")]
    );
    dom.remove_attribute(node, "CLASS").unwrap();
    assert!(dom.classes(node).is_empty());
    dom.remove_attribute(node, "absent").unwrap();
    assert_eq!(
        dom.set_attribute(node, "a b", "invalid"),
        Err(DomError::InvalidAttribute)
    );
    assert_eq!(dom.attribute(node, "a b"), None);
    let text = dom.create_text("x").unwrap();
    assert_eq!(
        dom.set_attribute(text, "a", "b"),
        Err(DomError::NotAnElement)
    );
    assert_eq!(
        dom.set_attribute(root, "a", "b"),
        Err(DomError::NotAnElement)
    );
}

#[test]
fn removing_an_absent_class_needs_no_room_for_a_class_attribute() {
    let mut dom = Dom::new();
    let root = dom.root();
    let node = element(&mut dom, root, "div");
    for index in 0..MAX_ATTRIBUTES {
        dom.set_attribute(node, &format!("a{index}"), "v").unwrap();
    }
    dom.clear_dirt();
    assert_eq!(dom.remove_class(node, "c"), Ok(()));
    assert_eq!(dom.toggle_class(node, "c", false), Ok(()));
    assert_eq!(dom.set_attribute(node, "a0", "v"), Ok(()));
    assert_eq!(dom.attribute(node, "class"), None);
    assert!(!dom.is_dirty());
}

#[test]
fn attribute_names_the_parser_would_not_read_as_one_name_are_refused() {
    let mut dom = Dom::new();
    let root = dom.root();
    let node = element(&mut dom, root, "div");
    dom.clear_dirt();
    for name in [
        "", "a=b", "a/b", "a\"", "a'b", "<a", "a>", "a\tb", "a\nb", "a\u{1}", "a\u{7F}",
    ] {
        assert_eq!(
            dom.set_attribute(node, name, "x"),
            Err(DomError::InvalidAttribute),
            "{name:?}"
        );
    }
    assert_eq!(dom.attributes(node).count(), 0);
    assert!(!dom.is_dirty());
    for name in ["xlink:href", "data-é", "[x]", "@click"] {
        dom.set_attribute(node, name, "x").unwrap();
        assert_eq!(dom.attribute(node, name), Some("x"));
    }
}

#[test]
fn class_names_with_html_whitespace_are_refused_and_other_spaces_kept() {
    let mut dom = Dom::new();
    let root = dom.root();
    let node = element(&mut dom, root, "div");
    for class in ["a\nb", "a\rb", "a\u{C}b", " a", "a "] {
        assert_eq!(
            dom.add_class(node, class),
            Err(DomError::InvalidClass),
            "{class:?}"
        );
    }
    assert_eq!(dom.attribute(node, "class"), None);
    dom.add_class(node, "a\u{A0}b").unwrap();
    dom.add_class(node, "c").unwrap();
    assert_eq!(dom.classes(node), ["a\u{A0}b", "c"]);
    dom.remove_class(node, "a\u{A0}b").unwrap();
    dom.remove_class(node, "c").unwrap();
    assert!(dom.classes(node).is_empty());
    assert_eq!(dom.attribute(node, "class"), Some(""));
}
