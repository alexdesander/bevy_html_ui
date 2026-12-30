//! `data-if` and `data-for`.

use super::*;

#[derive(Reflect, Clone)]
struct Lists {
    array: [u8; 3],
    slice: Cow<'static, [String]>,
}

#[test]
fn data_if_removes_its_element_and_inserts_a_fresh_copy_where_it_was() {
    let mut document =
        bound("<div id=a>x<p id=c data-if=\"p.alive\" title=\"{{p.name}}\">{{p.hp}}</p>y</div>");
    let mut sources = TestSources::with("p", player());
    assert_eq!(apply(&mut document, &sources), []);
    let first = by_id(&document, "c");
    assert_eq!(text(&document, "a"), "x5y");
    assert_eq!(attribute(&document, "c", "title"), Some("Ann"));
    assert_eq!(attribute(&document, "c", "data-if"), Some("p.alive"));
    sources.change::<Player>("p", |p| p.alive = false);
    apply(&mut document, &sources);
    assert!(!document.dom().contains(first));
    assert_eq!(document.dom().element_by_id("c"), None);
    assert_eq!(text(&document, "a"), "xy");
    sources.change::<Player>("p", |p| {
        p.alive = true;
        p.hp = 7;
    });
    apply(&mut document, &sources);
    let second = by_id(&document, "c");
    assert_ne!(first, second);
    assert_eq!(text(&document, "a"), "x7y");
    let dom = document.dom();
    let children: Vec<NodeId> = dom.children(by_id(&document, "a")).collect();
    assert_eq!(children.len(), 3);
    assert_eq!(children[1], second);
}

#[test]
fn loops_go_over_vecs_arrays_and_slices_in_order_with_item_and_index() {
    let mut document = bound(
        "<ul id=v><li data-for=\"name, i : p.items\">{{i}}={{name}};</li></ul>\
         <ol id=a><li data-for=\"n : l.array\">{{n * 2}}</li></ol>\
         <p id=s><b data-for=\"s : l.slice\">{{s}}</b></p>",
    );
    let mut sources = TestSources::with(
        "p",
        Player {
            items: vec!["a".into(), "b".into(), "c".into()],
            ..player()
        },
    );
    sources.set(
        "l",
        Lists {
            array: [1, 2, 3],
            slice: Cow::Owned(vec!["x".into(), "y".into()]),
        },
    );
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "v"), "0=a;1=b;2=c;");
    assert_eq!(text(&document, "a"), "246");
    assert_eq!(text(&document, "s"), "xy");
    let dom = document.dom();
    let first = dom.first_child(by_id(&document, "v")).unwrap();
    assert_eq!(dom.attribute(first, "data-for"), Some("name, i : p.items"));
}

#[test]
fn nested_loops_see_outer_names_and_inner_names_hide_outer_ones_and_sources() {
    let mut document = bound(
        "<div id=n><p data-for=\"bag, i : p.bags\">{{i}}{{bag.name}}:<b data-for=\"it, j : bag.items\">{{i}}.{{j}}{{it}}{{p.hp}} </b></p></div>\
         <div id=h><p data-for=\"it : p.items\"><b data-for=\"it : p.bags\">{{it.name}}</b></p></div>\
         <div id=s><i data-for=\"p : p.items\">{{p}}</i></div>",
    );
    let bag = |name: &str, items: &[&str]| Bag {
        name: name.into(),
        open: true,
        items: items.iter().map(|&item| item.into()).collect(),
    };
    let sources = TestSources::with(
        "p",
        Player {
            items: vec!["a".into(), "b".into()],
            bags: vec![bag("A", &["x", "y"]), bag("B", &["z"])],
            ..player()
        },
    );
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "n"), "0A:0.0x5 0.1y5 1B:1.0z5 ");
    assert_eq!(text(&document, "h"), "ABAB");
    assert_eq!(text(&document, "s"), "ab");
}

#[test]
fn data_if_with_data_for_filters_each_copy_after_the_loop() {
    let mut document = bound(
        "<ul id=f>x<li data-for=\"bag : p.bags\" data-if=\"bag.open\">{{bag.name}}</li><li id=end>.</li></ul>",
    );
    let bag = |name: &str, open: bool| Bag {
        name: name.into(),
        open,
        items: Vec::new(),
    };
    let mut sources = TestSources::with(
        "p",
        Player {
            bags: vec![bag("A", true), bag("B", false), bag("C", true)],
            ..player()
        },
    );
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "f"), "xAC.");
    sources.change::<Player>("p", |p| p.bags[1].open = true);
    apply(&mut document, &sources);
    assert_eq!(text(&document, "f"), "xABC.");
    sources.change::<Player>("p", |p| p.bags[0].open = false);
    apply(&mut document, &sources);
    assert_eq!(text(&document, "f"), "xBC.");
    sources.change::<Player>("p", |p| p.bags.clear());
    apply(&mut document, &sources);
    assert_eq!(text(&document, "f"), "x.");
}

#[test]
fn list_changes_update_copies_in_place_append_and_remove_from_the_end() {
    let mut document = bound("<ul id=l><li data-for=\"x : p.items\">{{x}}</li></ul>");
    let items = |list: &[&str]| {
        list.iter()
            .map(|&item| item.into())
            .collect::<Vec<String>>()
    };
    let mut sources = TestSources::with(
        "p",
        Player {
            items: items(&["a", "b", "c"]),
            ..player()
        },
    );
    apply(&mut document, &sources);
    let copies = |document: &Document| -> Vec<NodeId> {
        document.dom().children(by_id(document, "l")).collect()
    };
    let before = copies(&document);
    sources.change::<Player>("p", |p| p.items = items(&["c", "b", "a"]));
    apply(&mut document, &sources);
    assert_eq!(copies(&document), before);
    assert_eq!(text(&document, "l"), "cba");
    sources.change::<Player>("p", |p| p.items.push("d".into()));
    apply(&mut document, &sources);
    let grown = copies(&document);
    assert_eq!(grown[..3], before[..]);
    assert_eq!(text(&document, "l"), "cbad");
    sources.change::<Player>("p", |p| p.items.truncate(1));
    apply(&mut document, &sources);
    assert_eq!(copies(&document), [before[0]]);
    assert!(!document.dom().contains(grown[3]));
    sources.change::<Player>("p", |p| p.items.clear());
    apply(&mut document, &sources);
    assert_eq!(copies(&document), []);
}

#[test]
fn changing_one_entry_evaluates_only_its_copy_and_growing_by_one_makes_one_copy() {
    let mut document = bound(
        "<ul id=l><li data-for=\"bag : p.bags\" data-class-on=\"bag.open\">{{bag.name}}</li></ul><p>{{q.n}}</p>",
    );
    let bag = |name: &str| Bag {
        name: name.into(),
        open: true,
        items: Vec::new(),
    };
    let mut sources = TestSources::with(
        "p",
        Player {
            bags: vec![bag("A"), bag("B"), bag("C")],
            ..player()
        },
    );
    sources.set("q", Quest { n: 1 });
    apply(&mut document, &sources);
    // The list, two bindings per copy and the text outside.
    assert_eq!(document.work().evaluated, 1 + 6 + 1);
    let before: Vec<NodeId> = document.dom().descendants(by_id(&document, "l")).collect();
    let work = *document.work();
    sources.change::<Player>("p", |p| p.bags[1].name = "b".into());
    apply(&mut document, &sources);
    assert_eq!(document.work().evaluated - work.evaluated, 1 + 2);
    assert_eq!(text(&document, "l"), "AbC");
    let after: Vec<NodeId> = document.dom().descendants(by_id(&document, "l")).collect();
    assert_eq!(after, before);
    let work = *document.work();
    sources.change::<Player>("p", |p| p.bags.push(bag("D")));
    apply(&mut document, &sources);
    assert_eq!(document.work().evaluated - work.evaluated, 1 + 2);
    let copies: Vec<NodeId> = document.dom().children(by_id(&document, "l")).collect();
    assert_eq!(copies.len(), 4);
    assert_eq!(
        copies[..3],
        before.iter().copied().step_by(2).collect::<Vec<_>>()[..]
    );
    // A source no template reads costs the loop nothing.
    let work = *document.work();
    sources.change::<Quest>("q", |q| q.n = 2);
    apply(&mut document, &sources);
    assert_eq!(document.work().evaluated - work.evaluated, 1);
}

#[test]
fn selectors_dumps_and_child_lists_see_exactly_the_generated_nodes() {
    let body = "<ul id=l><li data-for=\"x : p.items\" class=\"{{x}}\">{{x}}</li></ul>\
                <div id=e><p data-if=\"p.alive\">t</p></div><span id=after></span>";
    let mut document = bound(body);
    let mut sources = TestSources::with(
        "p",
        Player {
            items: vec!["a".into(), "b".into(), "c".into()],
            alive: false,
            ..player()
        },
    );
    apply(&mut document, &sources);
    let expanded = bound(
        "<ul id=l><li data-for=\"x : p.items\" class=\"a\">a</li>\
         <li data-for=\"x : p.items\" class=\"b\">b</li>\
         <li data-for=\"x : p.items\" class=\"c\">c</li></ul>\
         <div id=e></div><span id=after></span>",
    );
    assert_eq!(dump::tree(document.dom()), dump::tree(expanded.dom()));
    let query = |document: &Document, selectors: &str| -> Vec<String> {
        let dom = document.dom();
        let selectors = SelectorList::parse(selectors).unwrap();
        let found = dom.query_selector_all(dom.root(), &selectors);
        found
            .into_iter()
            .map(|node| dom.text_content(node))
            .collect()
    };
    assert_eq!(query(&document, "li:nth-child(2)"), ["b"]);
    assert_eq!(query(&document, "li:first-child"), ["a"]);
    assert_eq!(query(&document, "li:last-child"), ["c"]);
    assert_eq!(query(&document, "li + li"), ["b", "c"]);
    assert_eq!(query(&document, "div:empty"), [""]);
    assert_eq!(query(&document, "ul + div + span"), [""]);
    assert_eq!(document.dom().children(by_id(&document, "l")).count(), 3);
    sources.change::<Player>("p", |p| {
        p.alive = true;
        p.items.truncate(1);
    });
    apply(&mut document, &sources);
    assert_eq!(query(&document, "div:empty"), Vec::<String>::new());
    assert_eq!(query(&document, "li:first-child:last-child"), ["a"]);
    assert_eq!(query(&document, "div > p:only-child"), ["t"]);
}

#[test]
fn data_for_and_data_if_on_body_are_reported_once_and_ignored() {
    let source = "<!DOCTYPE html>\n<html><head></head><body data-for=\"x : p.items\" data-if=\"false\"><p id=a>{{p.hp}}</p></body></html>";
    let mut document = bound_source(source);
    let mut sources = TestSources::with("p", player());
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(
        diagnostics,
        [Diagnostic {
            location: find(source, "x : p.items", 0),
            message: "`data-for` and `data-if` do not apply to `<body>`".into(),
        }]
    );
    assert_eq!(text(&document, "a"), "5");
    sources.change::<Player>("p", |p| p.hp = 6);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "a"), "6");
}

#[test]
fn a_loop_over_what_is_not_a_list_reports_it_and_makes_no_copies() {
    let source = source(
        "<ul id=l><li data-for=\"x : p.name\">{{x}}</li><li data-for=\"x : p.target\">{{x}}</li></ul>\
         <ol id=b><li data-for=\"x p.items\">{{x}}</li></ol>",
    );
    let mut document = bound_source(&source);
    let mut sources = TestSources::with("p", player());
    let diagnostics = apply(&mut document, &sources);
    let value_start = |needle: &str, nth: usize| {
        let Location { line, column } = find(&source, needle, nth);
        Location {
            line,
            column: column + needle.len() as u32,
        }
    };
    let found: Vec<(Location, bool)> = diagnostics
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.location,
                diagnostic.message.contains("not a list"),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (value_start("data-for=\"", 2), false),
            (value_start("data-for=\"", 0), true)
        ],
        "{diagnostics:?}"
    );
    assert_eq!(text(&document, "l"), "");
    assert_eq!(document.dom().children(by_id(&document, "b")).count(), 0);
    sources.change::<Player>("p", |p| p.hp = 1);
    assert_eq!(apply(&mut document, &sources), []);
}

#[test]
fn templates_inside_a_loop_that_does_not_parse_read_nothing() {
    let source = source(
        "<div id=d><p data-for=\"x in p.items\"><b data-if=\"x.a\">t</b><i data-for=\"y : x.l\">{{y}}</i></p></div>",
    );
    let mut document = bound_source(&source);
    let diagnostics = apply(&mut document, &TestSources::with("p", player()));
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].location, find(&source, "x in", 0));
    assert_eq!(text(&document, "d"), "");
}

#[test]
fn rust_removing_copies_or_a_templates_place_never_panics() {
    let mut document = bound(
        "<div id=a><ul id=l><li data-for=\"x : p.items\">{{x}}</li></ul><i id=t data-if=\"p.alive\">{{p.hp}}</i></div>",
    );
    let mut sources = TestSources::with(
        "p",
        Player {
            items: vec!["a".into(), "b".into(), "c".into()],
            ..player()
        },
    );
    apply(&mut document, &sources);
    let l = by_id(&document, "l");
    let second = document.dom().children(l).nth(1).unwrap();
    document.dom_mut().remove(second);
    let first = document.dom().first_child(l).unwrap();
    let elsewhere = by_id(&document, "a");
    document.dom_mut().append_child(elsewhere, first).unwrap();
    sources.change::<Player>("p", |p| p.hp = 6);
    assert_eq!(apply(&mut document, &sources), []);
    // A removed or moved copy is made anew at its place; the moved one is Rust's now.
    assert_eq!(text(&document, "l"), "abc");
    assert_eq!(text(&document, "t"), "6");
    document.dom_mut().remove(l);
    let t = by_id(&document, "t");
    document.dom_mut().remove(t);
    sources.change::<Player>("p", |p| p.items.push("d".into()));
    assert_eq!(apply(&mut document, &sources), []);
    sources.change::<Player>("p", |p| p.alive = false);
    assert_eq!(apply(&mut document, &sources), []);
    sources.change::<Player>("p", |p| p.alive = true);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "a"), "a6");
}

#[test]
fn a_fork_of_a_parsed_document_makes_its_copies_in_the_fork_only() {
    let parsed = html::parse(&source(
        "<ul id=l><li data-for=\"x : p.items\">{{x}}</li></ul>",
    ))
    .unwrap();
    let mut fork = Document::of_fork(
        &parsed.dom,
        &parsed.style_attributes,
        &parsed.image_sources,
        &parsed.binding_locations,
    );
    let sources = TestSources::with(
        "p",
        Player {
            items: vec!["a".into(), "b".into()],
            ..player()
        },
    );
    assert_eq!(apply(&mut fork, &sources), []);
    assert_eq!(text(&fork, "l"), "ab");
    let original = parsed.dom.element_by_id("l").unwrap();
    assert_eq!(parsed.dom.text_content(original), "{{x}}");
}

#[test]
fn templates_nested_as_deep_as_a_document_goes_apply_and_update() {
    // `<body>` is at depth 2, and the text below the last element is one deeper.
    let levels = crate::limits::MAX_DEPTH - 3;
    let open: String = (0..levels)
        .map(|level| match level % 3 {
            0 => "<div data-if=\"p.alive\">",
            1 => "<div data-for=\"it, i : p.items\">",
            _ => "<div data-for=\"bag : p.bags\" data-if=\"bag.open\">",
        })
        .collect();
    let mut document = bound(&format!("{open}{{{{p.hp}}}}{}", "</div>".repeat(levels)));
    let bag = Bag {
        name: "A".into(),
        open: true,
        items: Vec::new(),
    };
    let mut sources = TestSources::with(
        "p",
        Player {
            bags: vec![bag],
            ..player()
        },
    );
    assert_eq!(apply(&mut document, &sources), []);
    let body = document.dom().body().unwrap();
    assert_eq!(document.dom().text_content(body).trim(), "5");
    sources.change::<Player>("p", |p| p.hp = 6);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(document.dom().text_content(body).trim(), "6");
    sources.change::<Player>("p", |p| p.alive = false);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(document.dom().text_content(body).trim(), "");
}
