use serde_json::{Value, json};

use crate::{
    fixture::{fixture, scripted_node},
    shared::{self, points},
};

#[test]
fn a_recorded_tree_prints_as_the_crate_dumps_it() {
    let source = "<!DOCTYPE html><html><head></head><body>\
        <div id=\"x.y [z]\" class=\" b\ta b c#d\" title='say \"hi\" \\' data-a=\"\">\
        line\n\ttab \u{1}\u{8}\u{c}\u{7f} é</div><span id=\"\" class=\"\">s</span></body></html>";
    let mut dom = bevy_html_ui::html::parse(source).unwrap().dom;
    // The parser turns a carriage return into a line feed.
    let div = dom.element_by_id("x.y [z]").unwrap();
    dom.set_attribute(div, "data-r", "a\rb").unwrap();
    let element = |tag: &str, attributes: Value, children: Value| json!({ "tag": tag, "attributes": attributes, "rect": null, "props": [], "children": children });
    let text = |text: &str| json!({ "text": text, "rects": [] });
    let div = element(
        "div",
        json!([
            ["id", "x.y [z]"],
            ["class", " b\ta b c#d"],
            ["title", "say \"hi\" \\"],
            ["data-a", ""],
            ["data-r", "a\rb"]
        ]),
        json!([text("line\n\ttab \u{1}\u{8}\u{c}\u{7f} é")]),
    );
    let span = element(
        "span",
        json!([["id", ""], ["class", ""]]),
        json!([text("s")]),
    );
    let body = element("body", json!([]), json!([div, span]));
    let html = element(
        "html",
        json!([]),
        json!([element("head", json!([]), json!([])), body]),
    );
    let result = json!({ "tree": [html], "selectors": [] });
    let recorded = fixture("1", &result, &[], &[], false).unwrap();
    assert_eq!(
        recorded,
        format!(
            "# chromium 1 viewport 800x600\n{}",
            bevy_html_ui::dump::tree(&dom)
        )
    );
}

#[test]
fn boxes_properties_and_selectors_follow_their_nodes() {
    let result = json!({
        "tree": [{
            "tag": "html",
            "attributes": [],
            "rect": [0.0, -0.0, 800, 18.296875],
            "props": [["color", "rgb(0, 0, 0)"]],
            "children": [{ "text": "a b", "rects": [[8, 8, 0.1, 10], [8, 18, 1e-7, 10]] }],
        }],
        "selectors": [[[0], [0, 0]], null],
    });
    let selectors = ["html, html *".to_owned(), "p:nope".to_owned()];
    assert_eq!(
        fixture("1", &result, &selectors, &[], false).unwrap(),
        "# chromium 1 viewport 800x600\n\
         html @ 0 0 800 18.296875\n\
         \x20 | color: rgb(0, 0, 0)\n\
         \x20 \"a b\" @ 8 8 0.1 10; 8 18 0.0000001 10\n\
         ? html, html *\n0\n0/0\n? p:nope\n! invalid\n"
    );
    assert_eq!(
        fixture("1", &result, &selectors, &[], true).unwrap(),
        "# chromium 1 viewport 800x600\n\
         html\n\
         \x20 | color: rgb(0, 0, 0)\n\
         \x20 \"a b\"\n\
         ? html, html *\n0\n0/0\n? p:nope\n! invalid\n"
    );
}

#[test]
fn the_elements_at_each_point_follow_the_selectors_topmost_first() {
    let result = json!({
        "tree": [{ "tag": "html", "attributes": [], "rect": null, "props": [], "children": [] }],
        "selectors": [],
        "points": [[[0, 1, 2], [0, 1], [0]], [[0]]],
    });
    let points = points(&["10 20.5".to_owned(), "-0 1e1".to_owned()]).unwrap();
    assert_eq!(
        fixture("1", &result, &[], &points, false).unwrap(),
        "# chromium 1 viewport 800x600\nhtml\nat 10 20.5: 0/1/2 0/1 0\nat 0 10: 0\n"
    );
    for bad in ["1", "1 2 3", "x 1", "1 inf"] {
        assert!(shared::points(&[bad.to_owned()]).is_err(), "{bad}");
    }
}

#[test]
fn a_recorded_fixture_reads_back_as_the_tests_read_it() {
    let result = json!({
        "tree": [{
            "tag": "html",
            "attributes": [["class", "a b"]],
            "rect": [0.0, -0.0, 800, 18.296875],
            "props": [["color", "rgb(0, 0, 0)"]],
            "children": [{ "text": "a @ \"b\"", "rects": [[8, 8, 0.1, 10], [8, 18, 1e-7, 10]] }],
        }],
        "selectors": [[[0], [0, 0]], null],
        "points": [[[0, 0], [0]]],
    });
    let selectors = ["html, html *".to_owned(), "p:nope".to_owned()];
    let recorded = fixture("9.8", &result, &selectors, &[[10.0, 20.5]], false).unwrap();
    let expected = shared::Fixture {
        version: "9.8".to_owned(),
        nodes: vec![
            shared::FixtureNode {
                depth: 0,
                line: "html.a.b".to_owned(),
                rect: Some([0.0, 0.0, 800.0, 18.296875]),
                fragments: Vec::new(),
                props: vec![("color".to_owned(), "rgb(0, 0, 0)".to_owned())],
            },
            shared::FixtureNode {
                depth: 1,
                line: "\"a @ \\\"b\\\"\"".to_owned(),
                rect: None,
                fragments: vec![[8.0, 8.0, 0.1, 10.0], [8.0, 18.0, 1e-7, 10.0]],
                props: Vec::new(),
            },
        ],
        selectors: vec![
            shared::FixtureSelector {
                selector: selectors[0].clone(),
                matches: Some(vec![vec![0], vec![0, 0]]),
            },
            shared::FixtureSelector {
                selector: selectors[1].clone(),
                matches: None,
            },
        ],
        points: vec![shared::FixturePoint {
            x: 10.0,
            y: 20.5,
            elements: vec![vec![0, 0], vec![0]],
        }],
        steps: Vec::new(),
    };
    assert_eq!(shared::Fixture::parse(&recorded), Ok(expected));
    let bad = json!({ "tree": [], "selectors": [[[0, 1.5]]] });
    assert!(fixture("1", &bad, &selectors[..1], &[], false).is_err());
}

#[test]
fn a_script_or_an_attribute_named_on_anything_anywhere_in_the_tree_is_refused() {
    let tree = |tag: &str, attribute: &str| {
        json!({ "tag": "html", "attributes": [], "children": [
            { "text": "<script onclick=x>", "rects": [] },
            { "tag": "body", "attributes": [["data-on", ""], ["none", ""]], "children": [
                { "tag": tag, "attributes": [[attribute, "x()"]], "children": [] },
            ] },
        ] })
    };
    for (tag, attribute, refused) in [
        ("p", "title", None),
        (
            "p",
            "ONClick",
            Some("event-handler attribute (`ONClick` on <p>)"),
        ),
        ("p", "one", Some("event-handler attribute (`one` on <p>)")),
        ("p", "o", None),
        ("script", "type", Some("<script>")),
    ] {
        let result = scripted_node(&tree(tag, attribute));
        match refused {
            None => assert_eq!(result, Ok(()), "{tag} {attribute}"),
            Some(message) => assert!(
                result.as_ref().unwrap_err().ends_with(message),
                "{tag} {attribute}: {result:?}"
            ),
        }
    }
}
