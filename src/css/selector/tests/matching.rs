use crate::{
    Dom, ElementState, NodeId,
    css::{SelectorList, Specificity},
    html,
    limits::{MAX_CSS_NESTING, MAX_DEPTH, MAX_MATCH_STEPS},
};

const DOCUMENT: &str = "<!DOCTYPE html>
<html><head><title>t</title></head><body>
<div id=\"main\" class=\"box Wide\" data-kind=\"en-US\" lang=\"en\">
  <p class=\"first\">one</p>
  <p>two <span data-tags=\"a b  c\">s</span></p>
  <ul><li>a</li><li class=\"x\">b</li><li>c</li><li>d</li><li>e</li></ul>
  <section></section>
  <article> </article>
  <aside><!-- c --></aside>
</div>
<h1>h</h1><p>last</p>
</body></html>";

fn parse() -> Dom {
    html::parse(DOCUMENT).unwrap().dom
}

/// The elements `selectors` matches, each as its tag with its index
/// among the elements of that tag in tree order.
fn matched(dom: &Dom, selectors: &str) -> Vec<String> {
    let list = SelectorList::parse(selectors).unwrap_or_else(|error| panic!("{error}"));
    let mut seen: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for node in dom.descendants(dom.root()) {
        let Some(tag) = dom.tag(node) else { continue };
        let index = seen.iter().filter(|&&other| other == tag).count();
        seen.push(tag);
        if list.matches(dom, node).is_some() {
            found.push(format!("{tag}{index}"));
        }
    }
    found
}

#[test]
fn simple_selectors_and_combinators_match_as_in_a_browser() {
    let dom = parse();
    let cases: &[(&str, &[&str])] = &[
        ("li", &["li0", "li1", "li2", "li3", "li4"]),
        ("LI.x", &["li1"]),
        ("#main", &["div0"]),
        ("#MAIN", &[]),
        (".wide", &[]),
        (".Wide.box", &["div0"]),
        ("div p", &["p0", "p1"]),
        ("body p", &["p0", "p1", "p2"]),
        ("body > p", &["p2"]),
        ("html > p", &[]),
        ("p + p", &["p1"]),
        ("h1 + p", &["p2"]),
        ("p ~ ul", &["ul0"]),
        ("li ~ li", &["li1", "li2", "li3", "li4"]),
        ("li.x + li", &["li2"]),
        ("li.x ~ li", &["li2", "li3", "li4"]),
        ("div > p span", &["span0"]),
        ("div p > span", &["span0"]),
        ("p ~ * li + li", &["li1", "li2", "li3", "li4"]),
        ("body * li", &["li0", "li1", "li2", "li3", "li4"]),
        ("html li:first-child ~ li ~ li", &["li2", "li3", "li4"]),
        ("ul ~ article", &["article0"]),
        ("div > ul > li:first-child", &["li0"]),
        ("p, h1", &["p0", "p1", "h10", "p2"]),
    ];
    for (selectors, expected) in cases {
        assert_eq!(matched(&dom, selectors), *expected, "{selectors}");
    }
}

#[test]
fn attribute_selectors_follow_their_operators_and_case_flags() {
    let dom = parse();
    let cases: &[(&str, &[&str])] = &[
        ("[data-kind]", &["div0"]),
        ("[DATA-KIND]", &["div0"]),
        ("[data-kind=en-US]", &["div0"]),
        ("[data-kind=en-us]", &[]),
        ("[data-kind=en-us i]", &["div0"]),
        // HTML ignores the case of `lang`, `type` and some others.
        ("[lang=EN]", &["div0"]),
        ("[lang|=EN]", &["div0"]),
        ("[LANG^=E]", &["div0"]),
        ("[data-kind|=en]", &["div0"]),
        ("[data-kind|=EN i]", &["div0"]),
        ("[data-kind|=en-]", &[]),
        ("[data-kind^=en]", &["div0"]),
        ("[data-kind^=\"\"]", &[]),
        ("[data-kind$=US]", &["div0"]),
        ("[data-kind$=\"\"]", &[]),
        ("[data-kind*=\"-\"]", &["div0"]),
        ("[data-kind*=\"\"]", &[]),
        ("[data-tags~=b]", &["span0"]),
        ("[data-tags~=c]", &["span0"]),
        ("[data-tags~=\"a b\"]", &[]),
        ("[data-tags~=\"\"]", &[]),
        ("[class~=box]", &["div0"]),
        ("[id=main]", &["div0"]),
    ];
    for (selectors, expected) in cases {
        assert_eq!(matched(&dom, selectors), *expected, "{selectors}");
    }
}

#[test]
fn structural_pseudo_classes_count_element_siblings_only() {
    let dom = parse();
    let cases: &[(&str, &[&str])] = &[
        (":root", &["html0"]),
        ("li:first-child", &["li0"]),
        ("li:last-child", &["li4"]),
        ("span:only-child", &["span0"]),
        ("title:only-child", &["title0"]),
        ("li:nth-child(2)", &["li1"]),
        ("li:nth-child(odd)", &["li0", "li2", "li4"]),
        ("li:nth-child(even)", &["li1", "li3"]),
        ("li:nth-child(-n+2)", &["li0", "li1"]),
        ("li:nth-child(n+4)", &["li3", "li4"]),
        ("li:nth-child(3n)", &["li2"]),
        ("li:nth-child(0)", &[]),
        ("li:nth-child(-2n+5)", &["li0", "li2", "li4"]),
        ("li:nth-last-child(1)", &["li4"]),
        ("li:nth-last-child(2n)", &["li1", "li3"]),
        ("p:first-of-type", &["p0", "p2"]),
        ("p:last-of-type", &["p1", "p2"]),
        ("body > :first-of-type", &["div0", "h10", "p2"]),
        ("div > :nth-of-type(2)", &["p1"]),
        ("p:nth-of-type(1)", &["p0", "p2"]),
        ("p:nth-last-of-type(1)", &["p1", "p2"]),
        ("li:nth-last-of-type(2n)", &["li1", "li3"]),
        ("div > :nth-last-of-type(2)", &["p0"]),
        (
            "body :only-of-type",
            &[
                "div0", "span0", "ul0", "section0", "article0", "aside0", "h10", "p2",
            ],
        ),
        ("li:only-of-type", &[]),
        (":empty", &["section0", "aside0"]),
    ];
    for (selectors, expected) in cases {
        assert_eq!(matched(&dom, selectors), *expected, "{selectors}");
    }
}

#[test]
fn nth_pseudo_classes_with_extreme_a_and_b_follow_the_standard_without_overflow() {
    let dom = parse();
    let cases: &[(&str, &[&str])] = &[
        (
            "li:nth-child(-n+2147483647)",
            &["li0", "li1", "li2", "li3", "li4"],
        ),
        (
            "li:nth-child(n - 2147483648)",
            &["li0", "li1", "li2", "li3", "li4"],
        ),
        ("li:nth-child(-n - 2147483648)", &[]),
        ("li:nth-child(-2147483648n+2)", &["li1"]),
        ("li:nth-child(2147483647n+2147483647)", &[]),
        ("li:nth-last-child(-2147483648n-2147483648)", &[]),
        ("li:nth-of-type(99999999999999999999)", &[]),
    ];
    for (selectors, expected) in cases {
        assert_eq!(matched(&dom, selectors), *expected, "{selectors}");
    }
}

#[test]
fn empty_ignores_empty_text_and_sees_text_changes_at_once() {
    let mut dom = parse();
    let section = dom
        .descendants(dom.root())
        .find(|&node| dom.tag(node) == Some("section"))
        .unwrap();
    let text = dom.create_text("").unwrap();
    dom.append_child(section, text).unwrap();
    assert_eq!(matched(&dom, "section:empty"), ["section0"]);
    dom.set_text(text, " ").unwrap();
    assert_eq!(matched(&dom, "section:empty"), Vec::<String>::new());
    dom.set_text(text, "").unwrap();
    let child = dom.create_element("b").unwrap();
    dom.append_child(section, child).unwrap();
    assert_eq!(matched(&dom, "section:empty"), Vec::<String>::new());
}

#[test]
fn not_is_and_where_match_their_arguments() {
    let dom = parse();
    let cases: &[(&str, &[&str])] = &[
        ("li:not(.x)", &["li0", "li2", "li3", "li4"]),
        ("li:not(:first-child, :last-child)", &["li1", "li2", "li3"]),
        ("li:not(ul > :nth-child(n+2))", &["li0"]),
        ("p:not(div p)", &["p2"]),
        (":is(h1, section) + *", &["article0", "p2"]),
        (":is(div p, h1)", &["p0", "p1", "h10"]),
        (":where(.first, .x)", &["p0", "li1"]),
        ("li:is(:unknown, .x)", &["li1"]),
        ("li:is()", &[]),
        (":is(div) :is(span)", &["span0"]),
        ("li:not(:not(.x))", &["li1"]),
    ];
    for (selectors, expected) in cases {
        assert_eq!(matched(&dom, selectors), *expected, "{selectors}");
    }
}

#[test]
fn state_pseudo_classes_match_the_flags_set_through_the_dom() {
    let mut dom = parse();
    let li = |dom: &Dom, index: usize| {
        dom.descendants(dom.root())
            .filter(|&node| dom.tag(node) == Some("li"))
            .nth(index)
            .unwrap()
    };
    for selectors in [
        ":hover",
        ":active",
        ":focus",
        ":focus-visible",
        ":disabled",
        ":checked",
        ":focus-within",
    ] {
        assert_eq!(
            matched(&dom, selectors),
            Vec::<String>::new(),
            "{selectors}"
        );
    }
    let second = li(&dom, 1);
    dom.set_state(second, ElementState::HOVER, true).unwrap();
    // Focus sets `FOCUS_WITHIN` on the focused element and its ancestors.
    let chain: Vec<NodeId> = std::iter::successors(Some(second), |&node| dom.parent(node))
        .filter(|&node| dom.tag(node).is_some())
        .collect();
    dom.set_owned_state(second, ElementState::FOCUS, true)
        .unwrap();
    for &node in &chain {
        dom.set_owned_state(node, ElementState::FOCUS_WITHIN, true)
            .unwrap();
    }
    dom.set_state(li(&dom, 3), ElementState::ACTIVE, true)
        .unwrap();
    dom.set_owned_state(li(&dom, 3), ElementState::FOCUS_VISIBLE, true)
        .unwrap();
    assert_eq!(matched(&dom, "li:hover"), ["li1"]);
    assert_eq!(matched(&dom, ":focus"), ["li1"]);
    assert_eq!(matched(&dom, ":hover:focus"), ["li1"]);
    assert_eq!(matched(&dom, ":active"), ["li3"]);
    assert_eq!(matched(&dom, ":focus-visible"), ["li3"]);
    assert_eq!(matched(&dom, ":disabled, :checked"), Vec::<String>::new());
    assert_eq!(
        matched(&dom, "li:not(:hover)"),
        ["li0", "li2", "li3", "li4"]
    );
    assert_eq!(
        matched(&dom, ":focus-within"),
        ["html0", "body0", "div0", "ul0", "li1"]
    );
    for &node in &chain {
        dom.set_owned_state(node, ElementState::FOCUS_WITHIN, false)
            .unwrap();
    }
    assert_eq!(matched(&dom, ":focus-within"), Vec::<String>::new());
    assert_eq!(matched(&dom, ":hover"), ["li1"]);
}

#[test]
fn a_list_reports_the_highest_specificity_that_matches() {
    let dom = parse();
    let li = dom
        .descendants(dom.root())
        .find(|&node| dom.has_class(node, "x"))
        .unwrap();
    let list = SelectorList::parse("li, #nope, ul .x, :where(#main) li").unwrap();
    assert_eq!(list.matches(&dom, li), Some(Specificity::new(0, 1, 1)));
    let list = SelectorList::parse("p, #main").unwrap();
    assert_eq!(list.matches(&dom, li), None);
}

#[test]
fn root_is_the_element_child_of_the_document_only() {
    let mut dom = Dom::new();
    let html = dom.create_element("html").unwrap();
    dom.append_child(dom.root(), html).unwrap();
    let body = dom.create_element("body").unwrap();
    dom.append_child(html, body).unwrap();
    let loose = dom.create_element("html").unwrap();
    let root = SelectorList::parse(":root").unwrap();
    assert!(root.matches(&dom, html).is_some());
    assert!(root.matches(&dom, body).is_none());
    assert!(root.matches(&dom, loose).is_none());
    // The document refuses a second element, which would be a second root.
    assert!(dom.append_child(dom.root(), loose).is_err());
    assert!(root.matches(&dom, loose).is_none());
}

#[test]
fn text_nodes_the_document_and_removed_nodes_match_nothing() {
    let mut dom = parse();
    let list = SelectorList::parse("*, :not(p), :is(*)").unwrap();
    assert_eq!(list.matches(&dom, dom.root()), None);
    let text = dom
        .descendants(dom.root())
        .find(|&node| dom.text(node).is_some())
        .unwrap();
    assert_eq!(list.matches(&dom, text), None);
    let body = dom.body().unwrap();
    dom.remove(body);
    assert_eq!(list.matches(&dom, body), None);
}

/// A chain of `depth` nested `div`s below the document, and the innermost.
fn chain(depth: usize) -> (Dom, NodeId) {
    let mut dom = Dom::new();
    let mut parent = dom.root();
    for _ in 0..depth {
        let div = dom.create_element("div").unwrap();
        dom.append_child(parent, div).unwrap();
        parent = div;
    }
    (dom, parent)
}

fn steps(dom: &Dom, selector: &str, node: NodeId) -> (bool, usize) {
    SelectorList::parse(selector).unwrap().selectors()[0].matches_in_steps(dom, node)
}

#[test]
fn descendant_chains_on_a_deep_tree_take_a_step_per_ancestor_and_compound() {
    // Without restarts, matching `p div ... div` against a chain of divs
    // tries every way to pick the ancestors.
    let (dom, leaf) = chain(MAX_DEPTH);
    let selector = format!("p {}div", "div ".repeat(40));
    let (matched, steps) = steps(&dom, &selector, leaf);
    assert!(!matched);
    assert!(steps <= 2 * (MAX_DEPTH + 41), "{steps}");
}

#[test]
fn a_match_that_needs_too_many_steps_stops_and_fails() {
    // Each `:is()` tries its argument on every ancestor, so the steps
    // grow with the depth to the power of the nesting.
    let (dom, leaf) = chain(MAX_DEPTH);
    let nested = |levels: usize| {
        (0..levels).fold("p div".to_owned(), |inner, _| format!(":is({inner}) div"))
    };
    let (matched, few) = steps(&dom, &nested(1), leaf);
    assert!(!matched);
    assert!(few <= MAX_MATCH_STEPS, "{few}");

    let selector = nested(MAX_CSS_NESTING as usize - 1);
    let (matched, many) = steps(&dom, &selector, leaf);
    assert!(!matched);
    assert!(many > MAX_MATCH_STEPS, "{many}");
    assert!(many <= MAX_MATCH_STEPS + selector.len(), "{many}");
    // If the steps run out inside of `:not()`, this does not count as an
    // argument that failed, so there is no match.
    let (matched, _) = steps(&dom, &format!(":not({selector})"), leaf);
    assert!(!matched);
    let (matched, _) = steps(&dom, &format!(":not({})", nested(1)), leaf);
    assert!(matched);
}

#[test]
fn walks_over_siblings_and_descendants_count_as_steps() {
    let mut dom = Dom::new();
    let parent = dom.create_element("ul").unwrap();
    dom.append_child(dom.root(), parent).unwrap();
    let mut last = parent;
    for _ in 0..1000 {
        last = dom.create_element("li").unwrap();
        dom.append_child(parent, last).unwrap();
    }
    let first = dom.first_child(parent).unwrap();
    for (selector, node) in [
        (":nth-child(1000)", last),
        (":nth-last-child(1000)", first),
        (":nth-of-type(1000)", last),
        (":nth-last-of-type(1000)", first),
        ("li:first-child ~ li", last),
    ] {
        let (matched, steps) = steps(&dom, selector, node);
        assert!(matched, "{selector}");
        assert!((999..=5000).contains(&steps), "{selector}: {steps}");
    }
    // `:focus-within` reads a flag that focus keeps on the ancestors.
    let (matched, steps) = steps(&dom, ":not(:focus-within)", parent);
    assert!(matched);
    assert!(steps < 10, "{steps}");
}
