use super::*;
use crate::{Document, Dom, css::PropertyId};

#[test]
fn the_tree_dump_names_ids_classes_and_sorted_attributes() {
    let mut dom = Dom::new();
    let html = dom.create_element("html").unwrap();
    dom.append_child(dom.root(), html).unwrap();
    let div = dom.create_element("div").unwrap();
    dom.append_child(html, div).unwrap();
    dom.set_attribute(div, "title", "say \"hi\" \\ bye")
        .unwrap();
    dom.set_attribute(div, "class", "b a").unwrap();
    dom.set_attribute(div, "id", "main").unwrap();
    dom.set_attribute(div, "data-x", "").unwrap();
    let text = dom.create_text("line\n\ttab \u{1} é").unwrap();
    dom.append_child(div, text).unwrap();
    let span = dom.create_element("span").unwrap();
    dom.append_child(html, span).unwrap();
    dom.set_attribute(span, "id", "").unwrap();
    dom.set_attribute(span, "class", "c\u{1}").unwrap();
    let p = dom.create_element("p").unwrap();
    dom.append_child(html, p).unwrap();
    dom.set_attribute(p, "id", "a\nb").unwrap();
    assert_eq!(
        tree(&dom),
        "html\n  div#main.b.a [data-x=\"\" title=\"say \\\"hi\\\" \\\\ bye\"]\n    \"line\\n\\ttab \\u0001 é\"\n  span.c\\u0001\n  p#a\\nb\n"
    );
}

#[test]
fn the_style_dump_puts_each_property_under_its_element() {
    let parsed = crate::html::parse(
        "<!DOCTYPE html><html><head></head><body><p style=\"--x: a  b\">t</p></body></html>",
    )
    .unwrap();
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes);
    document.update_styles();
    let properties = [
        PropertyId::Display,
        PropertyId::MarginTop,
        PropertyId::Custom("--x".into()),
    ]
    .map(|property| (None, property));
    assert_eq!(
        styles(&document, &properties),
        "html\n  | display: block\n  | margin-top: 0px\n  | --x: \n  head\n    | display: none\n    | margin-top: 0px\n    | --x: \n  body\n    | display: block\n    | margin-top: 8px\n    | --x: \n    p [style=\"--x: a  b\"]\n      | display: block\n      | margin-top: 16px\n      | --x: a  b\n      \"t\"\n"
    );
}

#[test]
fn ids_and_classes_that_look_like_other_parts_of_a_line_are_escaped() {
    let mut dom = Dom::new();
    let html = dom.create_element("html").unwrap();
    dom.append_child(dom.root(), html).unwrap();
    let elements = [("x.y", "a.b"), ("x", "y a b"), ("x#y [z]", "c#d [e\\f")];
    for (id, class) in elements {
        let div = dom.create_element("div").unwrap();
        dom.append_child(html, div).unwrap();
        dom.set_attribute(div, "id", id).unwrap();
        dom.set_attribute(div, "class", class).unwrap();
    }
    assert_eq!(
        tree(&dom),
        "html\n  div#x\\.y.a\\.b\n  div#x.y.a.b\n  div#x\\#y\\ \\[z].c\\#d.\\[e\\\\f\n"
    );
}

#[test]
fn a_backslash_or_bracket_in_an_id_never_prints_like_another_tree() {
    let dump = |id: &str, class: Option<&str>, attribute: Option<(&str, &str)>| {
        let mut dom = Dom::new();
        let div = dom.create_element("div").unwrap();
        dom.append_child(dom.root(), div).unwrap();
        dom.set_attribute(div, "id", id).unwrap();
        if let Some(class) = class {
            dom.set_attribute(div, "class", class).unwrap();
        }
        if let Some((name, value)) = attribute {
            dom.set_attribute(div, name, value).unwrap();
        }
        tree(&dom)
    };
    let escaped_dot = dump("a\\.b", None, None);
    let backslash_then_class = dump("a\\", Some("b"), None);
    let bracketed = dump("a [b=\"c\"]", None, None);
    let attribute = dump("a", None, Some(("b", "c")));
    assert_eq!(escaped_dot, "div#a\\\\\\.b\n");
    assert_eq!(backslash_then_class, "div#a\\\\.b\n");
    assert_eq!(bracketed, "div#a\\ \\[b=\\\"c\\\"]\n");
    assert_eq!(attribute, "div#a [b=\"c\"]\n");
}
