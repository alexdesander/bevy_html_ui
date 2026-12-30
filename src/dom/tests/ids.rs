//! What ids name after removals, in clones, in forks and in other trees, and
//! what methods do with an id of the wrong kind of node.

use std::iter;

use super::*;
use crate::css::SelectorList;

#[test]
fn a_removed_node_id_never_names_a_later_node() {
    let mut dom = Dom::new();
    let document = dom.root();
    let root = element(&mut dom, document, "html");
    let a = element(&mut dom, root, "a");
    let child = element(&mut dom, a, "child");
    dom.remove(a);
    assert!(!dom.contains(a));
    assert!(!dom.contains(child));
    let later = element(&mut dom, root, "later");
    let other = element(&mut dom, root, "other");
    assert!(dom.contains(later) && dom.contains(other));
    assert_ne!(later, a);
    assert_ne!(other, child);
    assert_eq!(dom.tag(a), None);
    assert_eq!(dom.parent(child), None);
    assert_eq!(dom.kind(a), None);
    assert_eq!(dom.children(a).count(), 0);
    assert_eq!(dom.set_attribute(a, "x", "y"), Err(DomError::NoSuchNode));
    dom.remove(a);
    assert_eq!(tags(&dom, dom.children(root)), ["later", "other"]);
}

#[test]
fn mutations_of_the_wrong_kind_of_node_are_refused() {
    let mut dom = Dom::new();
    let root = dom.root();
    let node = element(&mut dom, root, "div");
    let text = dom.create_text("x").unwrap();
    dom.append_child(node, text).unwrap();
    let gone = element(&mut dom, node, "gone");
    dom.remove(gone);
    dom.clear_dirt();

    assert_eq!(dom.add_class(text, "a"), Err(DomError::NotAnElement));
    assert_eq!(dom.remove_class(root, "a"), Err(DomError::NotAnElement));
    assert_eq!(dom.toggle_class(gone, "a", true), Err(DomError::NoSuchNode));
    assert_eq!(dom.add_class(node, ""), Err(DomError::InvalidClass));
    assert_eq!(
        dom.add_class(node, "bad class"),
        Err(DomError::InvalidClass)
    );
    assert_eq!(dom.remove_class(node, "a\tb"), Err(DomError::InvalidClass));
    assert_eq!(dom.remove_attribute(text, "a"), Err(DomError::NotAnElement));
    assert_eq!(dom.remove_attribute(gone, "a"), Err(DomError::NoSuchNode));
    assert_eq!(dom.set_text(node, "y"), Err(DomError::NotText));
    assert_eq!(dom.set_text(root, "y"), Err(DomError::NotText));
    assert_eq!(dom.set_text(gone, "y"), Err(DomError::NoSuchNode));
    assert_eq!(dom.set_text_content(root, "y"), Err(DomError::NotAnElement));
    assert_eq!(dom.set_text_content(gone, "y"), Err(DomError::NoSuchNode));
    let hover = ElementState::HOVER;
    assert_eq!(
        dom.set_state(text, hover, true),
        Err(DomError::NotAnElement)
    );
    assert_eq!(
        dom.set_state(root, hover, true),
        Err(DomError::NotAnElement)
    );
    assert_eq!(dom.set_state(gone, hover, true), Err(DomError::NoSuchNode));
    assert!(!dom.is_dirty());
    assert_eq!(dom.text_content(root), "x");
}

#[test]
fn every_method_treats_an_id_of_another_tree_built_alike_as_naming_nothing() {
    // Built by the same steps, the two trees have their nodes in the same
    // slots with the same generations.
    let build = || {
        let mut dom = Dom::new();
        let root = dom.root();
        let html = element(&mut dom, root, "html");
        let body = element(&mut dom, html, "body");
        let p = element(&mut dom, body, "p");
        dom.set_attribute(p, "id", "a").unwrap();
        dom.set_attribute(p, "class", "c").unwrap();
        dom.set_attribute(p, "style", "color: red").unwrap();
        dom.set_state(p, ElementState::HOVER, true).unwrap();
        let text = dom.create_text("t").unwrap();
        dom.append_child(p, text).unwrap();
        let after = element(&mut dom, body, "i");
        dom.clear_dirt();
        (dom, [root, html, body, p, text, after])
    };
    let (_, foreign) = build();
    let [_, html, body, p, text, after] = foreign;
    let (mut dom, own) = build();
    let before = crate::dump::tree(&dom);
    let all = SelectorList::parse("*").unwrap();

    for node in foreign {
        assert!(!dom.contains(node));
        assert_eq!(dom.kind(node), None);
        assert_eq!(dom.parent(node), None);
        assert_eq!(dom.first_child(node), None);
        assert_eq!(dom.last_child(node), None);
        assert_eq!(dom.next_sibling(node), None);
        assert_eq!(dom.previous_sibling(node), None);
        assert_eq!(dom.children(node).count(), 0);
        assert_eq!(dom.descendants(node).count(), 0);
        assert_eq!(dom.text_content(node), "");
        assert_eq!(dom.query_selector(node, &all), None);
        assert_eq!(dom.query_selector_all(node, &all), []);
    }
    assert_eq!(dom.attribute(p, "id"), None);
    assert_eq!(dom.attributes(p).count(), 0);
    assert_eq!(dom.id(p), None);
    assert!(dom.classes(p).is_empty() && !dom.has_class(p, "c"));
    assert_eq!(dom.state(p), ElementState::empty());
    assert_eq!(dom.text(text), None);

    let error = Err(DomError::NoSuchNode);
    assert_eq!(dom.append_child(own[2], after), error);
    assert_eq!(dom.insert_before(own[2], after, None), error);
    assert_eq!(dom.insert_before(own[2], own[5], Some(p)), error);
    assert_eq!(dom.insert_before(body, own[5], None), error);
    let loose = dom.create_element("b").unwrap();
    assert_eq!(dom.append_child(html, loose), error);
    assert_eq!(dom.set_attribute(p, "x", "y"), error);
    assert_eq!(dom.remove_attribute(p, "class"), error);
    assert_eq!(dom.remove_style_property(p, "color"), error);
    assert_eq!(
        dom.set_style_property(p, "color", "blue")
            .unwrap_err()
            .message,
        DomError::NoSuchNode.to_string()
    );
    assert_eq!(dom.add_class(p, "d"), error);
    assert_eq!(dom.remove_class(p, "c"), error);
    assert_eq!(dom.toggle_class(p, "c", false), error);
    assert_eq!(dom.set_text(text, "u"), error);
    assert_eq!(dom.set_text_content(p, "u"), error);
    assert_eq!(dom.set_text_content(text, "u"), error);
    assert_eq!(dom.set_state(p, ElementState::HOVER, false), error);
    for node in foreign {
        dom.remove(node);
    }

    assert!(!dom.is_dirty() && dom.removed().is_empty() && dom.moved().is_empty());
    assert_eq!(crate::dump::tree(&dom), before);
    assert_eq!(dom.state(own[3]), ElementState::HOVER);
}

#[test]
fn a_clone_edited_apart_from_its_original_keeps_the_ids_both_had() {
    let mut dom = Dom::new();
    let root = dom.root();
    let html = element(&mut dom, root, "html");
    let a = element(&mut dom, html, "a");
    let b = element(&mut dom, html, "b");
    let mut copy = dom.clone();
    assert_eq!(copy.root(), root);

    copy.remove(a);
    dom.set_attribute(b, "x", "1").unwrap();
    assert!(!copy.contains(a) && dom.contains(a));
    assert_eq!(dom.tag(a), Some("a"));
    assert_eq!(copy.attribute(b, "x"), None);
    assert_eq!(dom.attribute(b, "x"), Some("1"));
    assert_eq!(copy.first_child(html), Some(b));
    assert_eq!(dom.first_child(html), Some(a));
    // A node created in `a`'s freed slot of the copy is not `a`.
    let reused = copy.create_element("c").unwrap();
    assert_eq!(reused.index(), a.index());
    assert_eq!(copy.tag(a), None);
    assert_eq!(dom.tag(reused), None);
    dom.remove(b);
    assert_eq!(copy.tag(b), Some("b"));
    assert_eq!(copy.set_attribute(b, "y", "2"), Ok(()));
}

#[test]
fn a_fork_is_an_equal_tree_whose_ids_differ_only_in_the_tree() {
    let mut dom = Dom::new();
    let root = dom.root();
    let html = element(&mut dom, root, "html");
    let a = element(&mut dom, html, "a");
    let b = element(&mut dom, html, "b");
    dom.set_attribute(b, "class", "x y").unwrap();
    let text = dom.create_text("hi").unwrap();
    dom.append_child(a, text).unwrap();
    // A freed slot, so generations are not all 0.
    let gone = dom.create_element("gone").unwrap();
    dom.remove(gone);
    let c = dom.create_element("c").unwrap();
    dom.append_child(html, c).unwrap();

    let mut fork = dom.fork();
    assert_eq!(crate::dump::tree(&fork), crate::dump::tree(&dom));
    for node in iter::once(root).chain(dom.descendants(root)) {
        let forked = dom.fork_id(&fork, node).unwrap();
        assert_ne!(forked, node);
        assert_eq!(
            (forked.index(), forked.generation()),
            (node.index(), node.generation())
        );
        assert_eq!(fork.tag(forked), dom.tag(node));
        assert!(fork.attributes(forked).eq(dom.attributes(node)));
        assert_eq!(fork.classes(forked), dom.classes(node));
        // Neither tree takes the other's ids.
        assert!(!fork.contains(node) && !dom.contains(forked));
    }
    assert_eq!(fork.fork_id(&dom, a), None);

    let fork_b = dom.fork_id(&fork, b).unwrap();
    fork.remove(dom.fork_id(&fork, c).unwrap());
    dom.set_attribute(b, "x", "1").unwrap();
    assert_eq!(dom.tag(c), Some("c"));
    assert_eq!(fork.attribute(fork_b, "x"), None);
    assert_eq!(fork.set_attribute(b, "x", "2"), Err(DomError::NoSuchNode));
    // A node created in the fork in `c`'s freed slot names nothing in the
    // original.
    let reused = fork.create_element("d").unwrap();
    assert_eq!(reused.index(), c.index());
    assert_eq!(dom.tag(reused), None);
    assert_eq!(dom.tag(c), Some("c"));
}
