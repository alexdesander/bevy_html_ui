//! The shape of the tree, traversal and queries.

use super::*;
use crate::css::SelectorList;

#[test]
fn queries_find_matches_below_the_scope_in_tree_order() {
    let mut dom = Dom::new();
    let root = dom.root();
    let html = element(&mut dom, root, "html");
    let body = element(&mut dom, html, "body");
    let section = element(&mut dom, body, "section");
    let first = element(&mut dom, section, "p");
    let inner = element(&mut dom, first, "span");
    let second = element(&mut dom, section, "p");
    let outside = element(&mut dom, body, "p");
    dom.add_class(second, "x").unwrap();
    let list = |selectors: &str| SelectorList::parse(selectors).unwrap();

    assert_eq!(
        dom.query_selector_all(root, &list("p, span")),
        [first, inner, second, outside]
    );
    assert_eq!(dom.query_selector(root, &list("p")), Some(first));
    assert_eq!(
        dom.query_selector(root, &list(".x, section span")),
        Some(inner)
    );
    // The scope itself is not a match, but selectors see its ancestors.
    assert_eq!(
        dom.query_selector_all(section, &list("body section, body p")),
        [first, second]
    );
    assert_eq!(dom.query_selector(first, &list("p")), None);
    assert_eq!(dom.query_selector(root, &list("div")), None);
    dom.remove(section);
    assert_eq!(dom.query_selector_all(section, &list("*")), []);
    assert_eq!(dom.query_selector_all(root, &list("p")), [outside]);
}

#[test]
fn nodes_link_up_as_inserted_and_iterate_in_tree_order() {
    let mut dom = Dom::new();
    let root = dom.root();
    let html = element(&mut dom, root, "HTML");
    let body = element(&mut dom, html, "body");
    let a = element(&mut dom, body, "a");
    let c = element(&mut dom, body, "c");
    let b = dom.create_element("b").unwrap();
    dom.insert_before(body, b, Some(c)).unwrap();
    let text = dom.create_text("x").unwrap();
    dom.append_child(a, text).unwrap();

    assert_eq!(dom.document_element(), Some(html));
    assert_eq!(dom.body(), Some(body));
    assert_eq!(dom.tag(html), Some("html"));
    assert_eq!(tags(&dom, dom.children(body)), ["a", "b", "c"]);
    assert_eq!(
        tags(&dom, dom.descendants(dom.root())),
        ["html", "body", "a", "'x'", "b", "c"]
    );
    assert_eq!(tags(&dom, dom.descendants(a)), ["'x'"]);
    assert_eq!(dom.previous_sibling(c), Some(b));
    assert_eq!(dom.next_sibling(a), Some(b));
    assert_eq!(dom.first_child(body), Some(a));
    assert_eq!(dom.last_child(body), Some(c));
    assert_eq!(dom.parent(text), Some(a));
    assert_eq!(dom.text_content(body), "x");
}

#[test]
fn inserting_a_node_that_has_a_parent_moves_it() {
    let mut dom = Dom::new();
    let document = dom.root();
    let root = element(&mut dom, document, "html");
    let a = element(&mut dom, root, "a");
    let b = element(&mut dom, root, "b");
    let child = element(&mut dom, a, "child");
    dom.append_child(b, child).unwrap();
    assert_eq!(dom.first_child(a), None);
    assert_eq!(dom.last_child(a), None);
    assert_eq!(dom.parent(child), Some(b));
    dom.insert_before(root, b, Some(a)).unwrap();
    assert_eq!(tags(&dom, dom.children(root)), ["b", "a"]);
}

#[test]
fn invalid_insertions_are_refused() {
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    let b = element(&mut dom, a, "b");
    let text = element(&mut dom, b, "c");
    let words = dom.create_text("words").unwrap();
    dom.append_child(text, words).unwrap();
    let loose = dom.create_element("loose").unwrap();

    assert_eq!(dom.append_child(b, a), Err(DomError::Cycle));
    assert_eq!(dom.append_child(a, a), Err(DomError::Cycle));
    assert_eq!(dom.append_child(a, root), Err(DomError::Cycle));
    assert_eq!(dom.append_child(words, loose), Err(DomError::NotAParent));
    assert_eq!(
        dom.insert_before(root, loose, Some(b)),
        Err(DomError::NotAChild)
    );
    assert_eq!(dom.create_element("1a"), Err(DomError::InvalidTag));
    assert_eq!(dom.create_element("a.b"), Err(DomError::InvalidTag));
    dom.remove(b);
    assert_eq!(dom.append_child(a, b), Err(DomError::NoSuchNode));
    assert_eq!(dom.append_child(b, loose), Err(DomError::NoSuchNode));
}

#[test]
fn the_document_holds_one_element_and_no_text() {
    let mut dom = Dom::new();
    let document = dom.root();
    let text = dom.create_text("x").unwrap();
    assert_eq!(
        dom.append_child(document, text),
        Err(DomError::DocumentChild)
    );
    let html = element(&mut dom, document, "html");
    let body = element(&mut dom, html, "body");
    let other = dom.create_element("other").unwrap();
    assert_eq!(
        dom.append_child(document, other),
        Err(DomError::DocumentChild)
    );
    assert_eq!(
        dom.insert_before(document, other, Some(html)),
        Err(DomError::DocumentChild)
    );
    assert_eq!(
        dom.append_child(document, body),
        Err(DomError::DocumentChild)
    );
    assert_eq!(dom.parent(body), Some(html));
    // The element child itself may be inserted again.
    dom.append_child(document, html).unwrap();
    dom.insert_before(document, html, Some(html)).unwrap();
    assert_eq!(tags(&dom, dom.children(document)), ["html"]);
    // Once it is gone, another element may take its place.
    dom.remove(html);
    dom.append_child(document, other).unwrap();
    assert_eq!(dom.document_element(), Some(other));
}

#[test]
fn inserting_a_node_before_itself_changes_nothing() {
    let mut dom = Dom::new();
    let document = dom.root();
    let root = element(&mut dom, document, "html");
    let a = element(&mut dom, root, "a");
    let b = element(&mut dom, root, "b");
    dom.clear_dirt();
    dom.insert_before(root, a, Some(a)).unwrap();
    assert!(!dom.is_dirty());
    assert_eq!(tags(&dom, dom.children(root)), ["a", "b"]);
    dom.remove(b);
    assert_eq!(
        dom.insert_before(root, a, Some(b)),
        Err(DomError::NoSuchNode)
    );
    dom.remove(document);
    assert!(dom.contains(document));
    assert_eq!(tags(&dom, dom.children(root)), ["a"]);
}

#[test]
fn element_by_id_finds_the_first_element_in_the_document() {
    let mut dom = Dom::new();
    let document = dom.root();
    let root = element(&mut dom, document, "html");
    let loose = dom.create_element("loose").unwrap();
    dom.set_attribute(loose, "id", "x").unwrap();
    let outer = element(&mut dom, root, "outer");
    let inner = element(&mut dom, outer, "inner");
    let after = element(&mut dom, root, "after");
    dom.set_attribute(after, "id", "x").unwrap();
    dom.set_attribute(inner, "id", "x").unwrap();
    assert_eq!(dom.element_by_id("x"), Some(inner));
    assert_eq!(dom.element_by_id("X"), None);
    dom.remove(outer);
    assert_eq!(dom.element_by_id("x"), Some(after));
}
