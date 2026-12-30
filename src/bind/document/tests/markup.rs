//! What each kind of binding sets, and what a failing one shows.

use super::*;

#[test]
fn the_parser_lists_where_each_binding_is_in_the_body_only() {
    let source = "<!DOCTYPE html>\n<html><head><title>{{t}}</title><style>p { }/*{{s}}*/</style></head><body class=\"{{a}}\">\n<p data-show=\"x\" title='a {{b}} &amp; {{c}}' id=p data-attr-x=y>x &amp; {{d}}<!-- -->{{'{{'}} {{e}}</p>\n</body></html>";
    let parsed = html::parse(source).unwrap();
    let dom = &parsed.dom;
    let p = dom.element_by_id("p").unwrap();
    let text_nodes: Vec<NodeId> = dom.children(p).collect();
    let found: Vec<(NodeId, Option<&str>, Vec<Location>)> = parsed
        .binding_locations
        .iter()
        .map(|(node, name, at)| (*node, name.as_deref(), at.clone()))
        .collect();
    let value_start = |needle: &str| {
        let Location { line, column } = find(source, needle, 0);
        Location {
            line,
            column: column + needle.len() as u32,
        }
    };
    assert_eq!(
        found,
        vec![
            (
                dom.body().unwrap(),
                Some("class"),
                vec![find(source, "{{a}}", 0)]
            ),
            (p, Some("data-show"), vec![value_start("data-show=\"")]),
            (
                p,
                Some("title"),
                vec![find(source, "{{b}}", 0), find(source, "{{c}}", 0)]
            ),
            (p, Some("data-attr-x"), vec![value_start("data-attr-x=")]),
            (text_nodes[0], None, vec![find(source, "{{d}}", 0)]),
            (
                text_nodes[1],
                None,
                vec![find(source, "{{'{{'}}", 0), find(source, "{{e}}", 0)]
            ),
        ]
    );
}

#[test]
fn values_show_in_text_and_attributes_as_specified() {
    let mut document = bound(
        "<p id=t>HP {{p.hp}}/{{p.speed}} {{p.name}} {{p.alive}} [{{p.target.name}}] {{p.state}} {{'{{'}}</p>\
         <a id=a href=\"/u/{{p.name}}?{{p.hp + 1}}\" data-attr-title=\"p.alive ? p.name : null\" \
         data-attr-hidden=\"!p.alive\" data-attr-x=\"p.hp\" data-attr-y=\"false\" y=\"kept?\"></a>",
    );
    let mut sources = TestSources::with("p", player());
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "t"), "HP 5/0.1 Ann true [] Alive {{");
    assert_eq!(attribute(&document, "a", "href"), Some("/u/Ann?6"));
    assert_eq!(attribute(&document, "a", "title"), Some("Ann"));
    assert_eq!(attribute(&document, "a", "hidden"), None);
    assert_eq!(attribute(&document, "a", "x"), Some("5"));
    assert_eq!(attribute(&document, "a", "y"), None);
    // Binding attributes stay as written.
    assert_eq!(attribute(&document, "a", "data-attr-x"), Some("p.hp"));
    sources.change::<Player>("p", |p| {
        p.alive = false;
        p.target = Some(Item {
            name: "Wolf".into(),
        });
        p.state = State::Dead;
    });
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "t"), "HP 5/0.1 Ann false [Wolf] Dead {{");
    assert_eq!(attribute(&document, "a", "title"), None);
    assert_eq!(attribute(&document, "a", "hidden"), Some(""));
}

#[test]
fn classes_toggle_on_the_evaluated_class_and_styles_compose_in_order() {
    let mut document = bound(
        "<div id=c class=\"base {{p.alive ? 'on' : 'off'}}\" data-class-dead=\"!p.alive\" data-class-big=\"p.hp > 3\"></div>\
         <div id=k class=\"x y\" data-class-y=\"p.hp > 9\"></div>\
         <div id=n data-class-z=\"p.alive\"></div>\
         <div id=s style=\"color: {{p.color}};\" data-style-width=\"p.hp + 'px'\" data-style-height=\"null\" data-show=\"p.alive\"></div>\
         <div id=h data-show=\"p.alive\"></div>",
    );
    let mut sources = TestSources::with("p", player());
    assert_eq!(apply(&mut document, &sources), []);
    let classes = |document: &Document, id: &str| -> Vec<String> {
        let mut classes: Vec<String> = document
            .dom()
            .classes(by_id(document, id))
            .iter()
            .map(|class| class.to_string())
            .collect();
        classes.sort();
        classes
    };
    assert_eq!(classes(&document, "c"), ["base", "big", "on"]);
    assert_eq!(classes(&document, "k"), ["x"]);
    assert_eq!(classes(&document, "n"), ["z"]);
    assert_eq!(
        attribute(&document, "s", "style"),
        Some("color: red; width: 5px")
    );
    assert_eq!(attribute(&document, "h", "style"), None);
    assert!(document.update_styles().is_empty());
    sources.change::<Player>("p", |p| {
        p.alive = false;
        p.hp = 1;
        p.color = "blue".into();
    });
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(classes(&document, "c"), ["base", "dead", "off"]);
    assert_eq!(attribute(&document, "n", "class"), None);
    assert_eq!(
        attribute(&document, "s", "style"),
        Some("color: blue; width: 1px; display: none")
    );
    assert_eq!(attribute(&document, "h", "style"), Some("display: none"));
    assert!(document.update_styles().is_empty());
    let display = |document: &Document, id: &str| {
        let style = document.style(by_id(document, id)).unwrap();
        let property = crate::css::PropertyId::from_name("display").unwrap();
        style.get(&property).to_css()
    };
    assert_eq!(display(&document, "s"), "none");
    // A value that is not one declaration is an error, and leaves it out.
    let mut document = bound("<div id=s data-style-color=\"p.color\"></div>");
    let sources = TestSources::with(
        "p",
        Player {
            color: "red; display: none".into(),
            ..player()
        },
    );
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(attribute(&document, "s", "style"), None);
}

#[test]
fn failing_bindings_show_their_failure_values() {
    let mut document = bound(
        "<p id=t>a{{p.nope}}b</p>\
         <div id=d title=\"{{p.items}}\" data-attr-alt=\"p.items\" class=\"c {{p.nope}}\" \
         data-class-x=\"p.nope\" data-style-color=\"p.items\" style=\"width: 1px\" data-show=\"p.nope\"></div>\
         <div id=e data-show=\"1 +\" data-attr-name=\")\">{{ 1 + }}</div>",
    );
    let sources = TestSources::with("p", player());
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(diagnostics.len(), 10, "{diagnostics:#?}");
    assert_eq!(text(&document, "t"), "");
    assert_eq!(attribute(&document, "d", "title"), None);
    assert_eq!(attribute(&document, "d", "alt"), None);
    assert_eq!(attribute(&document, "d", "class"), None);
    assert_eq!(
        attribute(&document, "d", "style"),
        Some("width: 1px; display: none")
    );
    assert_eq!(attribute(&document, "e", "style"), Some("display: none"));
    assert_eq!(attribute(&document, "e", "name"), None);
    assert_eq!(text(&document, "e"), "");
}

#[test]
fn an_empty_bound_text_counts_as_absent() {
    let css = "div:empty { height: 3px; background: blue } div:empty + p { color: red } body { font: 10px Ahem; margin: 0 }";
    let mut fonts = TestFonts::ahem();
    let viewport = Viewport {
        width: 100.0,
        height: 100.0,
        scale: 1.0,
    };
    let mut document =
        bound("<div id=d>{{p.target.name}}</div><p>a <!---->{{p.target.name}}<!----> b</p>");
    document.set_sheets(vec![sheet(css)]);
    document.set_viewport(viewport);
    let sources = TestSources::with("p", player());
    apply(&mut document, &sources);
    document.update(&mut fonts.env());
    let mut expected = bound("<div id=d></div><p>a <!----><!----> b</p>");
    expected.set_sheets(vec![sheet(css)]);
    expected.set_viewport(viewport);
    expected.update(&mut fonts.env());
    assert_eq!(dump::display_list(&document), dump::display_list(&expected));
}

#[test]
fn an_attribute_a_binding_cannot_set_is_reported_at_the_binding() {
    let attributes: String = (1..MAX_ATTRIBUTES)
        .map(|index| format!(" a{index}"))
        .collect();
    let body = format!("<p{attributes} data-attr-x=\"1\"></p>");
    let source = source(&body);
    let mut document = bound_source(&source);
    let diagnostics = apply(&mut document, &TestSources::default());
    let Location { line, column } = find(&source, "data-attr-x=\"", 0);
    let at = Location {
        line,
        column: column + 13,
    };
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].location, at, "{diagnostics:?}");
}

#[test]
fn a_fork_of_a_parsed_document_keeps_its_bindings() {
    let parsed = html::parse(&source("<p id=a title=\"{{p.name}}\">{{p.hp}}</p>")).unwrap();
    let mut fork = Document::of_fork(
        &parsed.dom,
        &parsed.style_attributes,
        &parsed.image_sources,
        &parsed.binding_locations,
    );
    assert_eq!(apply(&mut fork, &TestSources::with("p", player())), []);
    assert_eq!(text(&fork, "a"), "5");
    assert_eq!(attribute(&fork, "a", "title"), Some("Ann"));
}
