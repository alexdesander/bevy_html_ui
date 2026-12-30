//! The limits on nodes, attributes and depth.

use super::*;
use crate::limits::{MAX_ATTRIBUTES, MAX_DEPTH, MAX_NODES};

#[test]
fn the_node_limit_is_enforced() {
    let mut dom = Dom::new();
    let mut last = None;
    for _ in 1..MAX_NODES {
        last = Some(dom.create_text("").unwrap());
    }
    assert_eq!(dom.create_element("div"), Err(DomError::TooManyNodes));
    dom.remove(last.unwrap());
    assert!(dom.create_text("").is_ok());
}

#[test]
fn the_attribute_limit_is_enforced() {
    let mut dom = Dom::new();
    let root = dom.root();
    let node = element(&mut dom, root, "div");
    for index in 0..MAX_ATTRIBUTES {
        dom.set_attribute(node, &format!("a{index}"), "").unwrap();
    }
    assert_eq!(
        dom.set_attribute(node, "one-more", ""),
        Err(DomError::TooManyAttributes)
    );
    assert_eq!(dom.set_attribute(node, "A0", "changed"), Ok(()));
    assert_eq!(dom.attribute(node, "a0"), Some("changed"));
    assert_eq!(dom.attributes(node).count(), MAX_ATTRIBUTES);
    assert_eq!(dom.add_class(node, "c"), Err(DomError::TooManyAttributes));
    assert!(!dom.has_class(node, "c"));
    dom.remove_attribute(node, "a1").unwrap();
    dom.set_attribute(node, "class", "a").unwrap();
    dom.add_class(node, "c").unwrap();
    assert!(dom.has_class(node, "c"));
}

#[test]
fn the_depth_limit_is_enforced() {
    let mut dom = Dom::new();
    let mut parent = dom.root();
    for _ in 0..MAX_DEPTH {
        parent = element(&mut dom, parent, "div");
    }
    let extra = dom.create_element("div").unwrap();
    assert_eq!(dom.append_child(parent, extra), Err(DomError::TooDeep));

    let top = dom.first_child(dom.root()).unwrap();
    let deep = dom.create_element("div").unwrap();
    let below = element(&mut dom, deep, "div");
    assert_eq!(dom.parent(below), Some(deep));
    let second = dom.first_child(top).unwrap();
    // Below a node at depth MAX_DEPTH - 1, `deep`'s child would sit one
    // level too deep.
    let host = dom.descendants(top).nth(MAX_DEPTH - 3).unwrap();
    assert_eq!(dom.append_child(host, deep), Err(DomError::TooDeep));
    assert!(dom.append_child(second, deep).is_ok());
}
