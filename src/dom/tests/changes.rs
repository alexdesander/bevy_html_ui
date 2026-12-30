//! The change tracking.

use super::*;
use crate::limits::MAX_NODES;

#[test]
fn mutations_mark_the_node_and_its_ancestors() {
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    let b = element(&mut dom, a, "b");
    let text = dom.create_text("x").unwrap();
    dom.append_child(b, text).unwrap();
    dom.set_attribute(b, "class", "c").unwrap();
    dom.clear_dirt();
    assert!(!dom.is_dirty());

    dom.set_text(text, "x").unwrap();
    dom.set_attribute(b, "class", "c").unwrap();
    dom.add_class(b, "c").unwrap();
    dom.set_state(b, ElementState::HOVER, false).unwrap();
    assert!(!dom.is_dirty(), "a change to the same value is no change");

    dom.set_text(text, "y").unwrap();
    assert_eq!(dom.dirt(text), Dirt::TEXT);
    assert_eq!(dom.dirt(b), Dirt::DESCENDANT);
    assert_eq!(dom.dirt(root), Dirt::DESCENDANT);
    dom.add_class(b, "d").unwrap();
    assert_eq!(
        dom.dirt(b),
        Dirt::DESCENDANT | Dirt::ATTRIBUTE | Dirt::CLASS
    );
    dom.set_state(a, ElementState::HOVER | ElementState::ACTIVE, true)
        .unwrap();
    dom.set_state(a, ElementState::HOVER, false).unwrap();
    assert_eq!(dom.state(a), ElementState::ACTIVE);
    assert!(dom.dirt(a).contains(Dirt::STATE));

    dom.clear_dirt();
    dom.remove(b);
    assert_eq!(dom.dirt(a), Dirt::CHILDREN);
    assert_eq!(dom.removed(), [b, text]);
    assert!(dom.is_dirty());
    dom.clear_dirt();
    assert!(dom.removed().is_empty() && !dom.is_dirty());
}

#[test]
fn more_freed_or_moved_nodes_than_the_node_limit_are_not_listed() {
    let mut dom = Dom::new();
    let churn = |dom: &mut Dom| {
        let node = dom.create_text("").unwrap();
        dom.remove(node);
    };
    for _ in 0..MAX_NODES {
        churn(&mut dom);
    }
    assert!(!dom.unlisted());
    assert_eq!(dom.removed().len(), MAX_NODES);
    let root = dom.root();
    let html = element(&mut dom, root, "html");
    let other = element(&mut dom, html, "div");
    let child = element(&mut dom, html, "p");
    dom.append_child(other, child).unwrap();
    assert_eq!(dom.moved(), [child]);
    churn(&mut dom);
    churn(&mut dom);
    dom.append_child(html, child).unwrap();
    assert!(dom.unlisted() && dom.removed().is_empty() && dom.moved().is_empty());
    dom.clear_dirt();
    assert!(!dom.unlisted());

    for round in 0..MAX_NODES {
        let parent = if round % 2 == 0 { other } else { html };
        dom.append_child(parent, child).unwrap();
    }
    churn(&mut dom);
    assert!(!dom.unlisted());
    assert_eq!((dom.moved().len(), dom.removed().len()), (MAX_NODES, 1));
    dom.append_child(other, child).unwrap();
    assert!(dom.unlisted() && dom.removed().is_empty() && dom.moved().is_empty());
}

#[test]
fn a_moved_node_takes_its_dirt_below_the_new_parent() {
    let mut dom = Dom::new();
    let document = dom.root();
    let root = element(&mut dom, document, "html");
    let from = element(&mut dom, root, "from");
    let to = element(&mut dom, root, "to");
    let moved = element(&mut dom, from, "moved");
    let text = dom.create_text("x").unwrap();
    dom.append_child(moved, text).unwrap();
    let clean = element(&mut dom, from, "clean");
    dom.clear_dirt();

    dom.append_child(to, clean).unwrap();
    assert_eq!(dom.dirt(to), Dirt::CHILDREN);
    dom.set_text(text, "y").unwrap();
    dom.append_child(to, moved).unwrap();
    assert_eq!(dom.dirt(moved), Dirt::DESCENDANT);
    assert_eq!(dom.dirt(to), Dirt::CHILDREN | Dirt::DESCENDANT);
}

#[test]
fn moving_a_node_marks_its_old_and_new_parent() {
    let mut dom = Dom::new();
    let document = dom.root();
    let root = element(&mut dom, document, "html");
    let from = element(&mut dom, root, "from");
    let to = element(&mut dom, root, "to");
    let moved = element(&mut dom, from, "moved");
    dom.clear_dirt();
    dom.append_child(to, moved).unwrap();
    assert_eq!(dom.dirt(from), Dirt::CHILDREN);
    assert_eq!(dom.dirt(to), Dirt::CHILDREN);
    assert_eq!(dom.dirt(root), Dirt::DESCENDANT);
    assert!(dom.dirt(moved).is_empty());
    assert!(dom.removed().is_empty());
}
