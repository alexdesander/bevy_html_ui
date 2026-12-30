//! Where problems are located, and that each is returned once.

use super::super::diagnostics::MAX_REPORTED;
use super::*;
use crate::{NodeId, css::Stylesheet, limits::MAX_DIAGNOSTICS};
use std::sync::Arc;

#[test]
fn a_var_cycle_in_the_second_sheet_is_reported_in_it_at_its_declarations() {
    let source = "<!DOCTYPE html>\n<html><head></head><body><p id=\"a\"></p></body></html>";
    let mut document = Document::new(html::parse(source).unwrap().dom);
    document.set_sheets(vec![
        sheet("p { color: var(--none, red) }"),
        sheet("p { padding-left: 1px }\n#a {\n  --x: var(--y);\n    --y: var(--x) }"),
    ]);
    let mut found: Vec<(StyleOrigin, Location)> = document
        .update_styles()
        .into_iter()
        .map(|d| (d.origin, d.diagnostic.location))
        .collect();
    found.sort_by_key(|(_, location)| (location.line, location.column));
    let at = |line, column| (StyleOrigin::Sheet(1), Location { line, column });
    assert_eq!(found, [at(3, 3), at(4, 5)]);
}

#[test]
fn late_diagnostics_name_the_imported_sheet_style_element_or_attribute_they_are_in() {
    let source = "<!DOCTYPE html>\n<html><head><link rel=\"stylesheet\" href=\"main.css\">\n\
                  <style>\n#a {\n  padding-left: var(--none) }\n</style></head>\
                  <body><p id=\"a\" style=\"--s: var(--s)\"></p></body></html>";
    let parsed = html::parse(source).unwrap();
    let files = [
        ("main.css", "@import \"sub.css\";\n#a { --m: var(--m) }"),
        ("sub.css", "\n\n  #a { color: var(--none) }"),
    ];
    let mut load = |url: &str, _: Option<&str>| {
        let (url, css) = files.iter().find(|(name, _)| *name == url)?;
        Some(crate::css::LoadedSheet {
            sheet: Arc::new(Stylesheet::parse(css, Location::START).0),
            url: String::from(*url),
        })
    };
    let mut inline = |css: &str, start| Arc::new(Stylesheet::parse(css, start).0);
    let (entries, _) = crate::css::expand_sheets(&parsed.styles, &mut load, &mut inline);
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes);
    document.set_sheets(entries);
    let a = document.dom().element_by_id("a").unwrap();
    let mut found: Vec<(StyleOrigin, Location)> = document
        .update_styles()
        .into_iter()
        .map(|d| (d.origin, d.diagnostic.location))
        .collect();
    found.sort_by_key(|(origin, _)| format!("{origin:?}"));
    let at = |line, column| Location { line, column };
    assert_eq!(
        found,
        [
            // `sub.css`, imported, comes first, then `main.css`, then the `<style>`.
            (StyleOrigin::Sheet(0), at(3, 8)),
            (StyleOrigin::Sheet(1), at(2, 6)),
            (StyleOrigin::Sheet(2), at(5, 3)),
            (StyleOrigin::StyleAttribute(a), at(6, 39)),
        ]
    );
}

#[test]
fn late_diagnostics_follow_their_sheet_to_its_new_index_and_text() {
    let source = "<!DOCTYPE html>\n<html><head></head><body><p id=\"a\"></p></body></html>";
    let mut document = Document::new(html::parse(source).unwrap().dom);
    let plain = sheet("p { padding-left: 1px }");
    let cycle = sheet("#a { --x: var(--x) }");
    let origins = |document: &mut Document| -> Vec<(StyleOrigin, Location)> {
        document
            .update_styles()
            .into_iter()
            .map(|d| (d.origin, d.diagnostic.location))
            .collect()
    };
    let at = |sheet, column| (StyleOrigin::Sheet(sheet), Location { line: 1, column });
    document.set_sheets(vec![plain.clone(), cycle.clone()]);
    assert_eq!(origins(&mut document), [at(1, 6)]);
    document.set_sheets(vec![cycle]);
    assert_eq!(origins(&mut document), [at(0, 6)]);
    document.set_sheets(vec![sheet("\n#a { color: var(--none) }"), plain]);
    let moved = origins(&mut document);
    assert_eq!(
        moved,
        [(StyleOrigin::Sheet(0), Location { line: 2, column: 6 })]
    );
    // Nothing of the earlier sheets is left over.
    let a = document.dom().element_by_id("a").unwrap();
    assert_eq!(document.style(a).unwrap().custom.get("--x"), None);
}

#[test]
fn a_document_of_a_clone_of_a_parsed_tree_places_style_attribute_diagnostics_in_the_html() {
    const SOURCE: &str =
        "<!DOCTYPE html><html><head></head><body><p style=\"colr: red\"></p></body></html>";
    let parsed = html::parse(SOURCE).unwrap();
    let mut document =
        Document::with_style_locations(parsed.dom.clone(), parsed.style_attributes.clone());
    document.set_viewport(VIEWPORT);
    let diagnostics = document.update_styles();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].diagnostic.location,
        Location {
            line: 1,
            column: 51
        }
    );
    // A tree parsed from the same text is another tree, so the locations are
    // not for its nodes.
    let again = html::parse(SOURCE).unwrap();
    let mut document = Document::with_style_locations(again.dom, parsed.style_attributes);
    document.set_viewport(VIEWPORT);
    let diagnostics = document.update_styles();
    assert_eq!(diagnostics[0].diagnostic.location, Location::START);
}

#[test]
fn a_document_of_a_fork_of_a_parsed_tree_places_style_attribute_diagnostics_in_the_html() {
    // The plugin builds an instance from its source in this way.
    let parsed = html::parse(
        "<!DOCTYPE html><html><head></head><body><p style=\"colr: red\"></p></body></html>",
    )
    .unwrap();
    let mut document = Document::of_fork(
        &parsed.dom,
        &parsed.style_attributes,
        &parsed.image_sources,
        &parsed.binding_locations,
    );
    let p = parsed
        .dom
        .body()
        .and_then(|body| parsed.dom.first_child(body));
    assert!(p.is_some() && !document.dom().contains(p.unwrap()));
    document.set_viewport(VIEWPORT);
    let diagnostics = document.update_styles();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].diagnostic.location,
        Location {
            line: 1,
            column: 51
        }
    );
}

#[test]
fn a_style_attribute_changed_before_the_first_update_is_located_from_1_1() {
    let parsed = html::parse(
        "<!DOCTYPE html><html><head></head><body><p style=\"color: red\"></p></body></html>",
    )
    .unwrap();
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes);
    let dom = document.dom_mut();
    let p = dom.body().and_then(|body| dom.first_child(body)).unwrap();
    dom.set_attribute(p, "style", "colr: red").unwrap();
    let diagnostics = document.update_styles();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].diagnostic.location, Location::START);
}

#[test]
fn style_attribute_diagnostics_are_placed_in_the_html_and_returned_once() {
    let (mut document, diagnostics) = styled(
        "",
        "\n<p id=\"a\" style=\"color: red; colr: blue; padding-left: var(--none)\"></p>\
         <p id=\"b\" style='width: -1px'></p>",
    );
    let a = document.dom().element_by_id("a").unwrap();
    let b = document.dom().element_by_id("b").unwrap();
    let found: Vec<(StyleOrigin, Location, &str)> = diagnostics
        .iter()
        .map(|d| {
            (
                d.origin,
                d.diagnostic.location,
                d.diagnostic.message.as_str(),
            )
        })
        .collect();
    let at = |column| Location { line: 3, column };
    assert_eq!(
        found,
        [
            (
                StyleOrigin::StyleAttribute(a),
                at(30),
                "unknown property `colr`"
            ),
            (
                StyleOrigin::StyleAttribute(b),
                at(90),
                "invalid value for `width`"
            ),
            // Found when substituting, after parsing.
            (
                StyleOrigin::StyleAttribute(a),
                at(42),
                "`padding-left` uses `var()` of a custom property without a value and \
                 without a fallback, so it is invalid"
            ),
        ]
    );
    document.dom_mut().add_class(a, "x").unwrap();
    assert!(document.update_styles().is_empty());
    // A changed attribute is parsed again, and located from 1:1.
    document
        .dom_mut()
        .set_attribute(a, "style", "top: x")
        .unwrap();
    let diagnostics = document.update_styles();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].diagnostic.location, Location::START);
}

#[test]
fn an_update_returns_at_most_the_diagnostic_limit_and_none_of_them_again() {
    let count = MAX_DIAGNOSTICS + 50;
    let css: String = (0..count)
        .map(|i| format!(".e{i} {{ color: var(--none) }}\n"))
        .collect();
    let body: String = (0..count)
        .map(|i| format!("<p class=\"e{i}\"></p>"))
        .collect();
    let (mut document, first) = styled(&css, &body);
    assert_eq!(first.len(), MAX_DIAGNOSTICS);
    assert!(
        first[MAX_DIAGNOSTICS - 1]
            .diagnostic
            .message
            .contains("left out")
    );
    assert_eq!(first[MAX_DIAGNOSTICS - 1].origin, StyleOrigin::Document);
    let body = document.dom().body().unwrap();
    document.dom_mut().add_class(body, "x").unwrap();
    let second = document.update_styles();
    assert!(
        second.iter().all(|diagnostic| !first.contains(diagnostic)),
        "{second:?}"
    );
}

#[test]
fn once_the_remembered_diagnostics_are_full_the_last_one_says_new_ones_are_left_out() {
    let count = MAX_REPORTED + 10;
    let css: String = (0..count)
        .map(|i| format!(".e{i} {{ color: var(--none) }}\n"))
        .collect();
    let body: String = (0..count)
        .map(|i| format!("<p class=\"e{i}\"></p>"))
        .collect();
    let (mut document, first) = styled(&css, &format!("<p id=\"a\"></p>{body}"));
    assert_eq!(first.len(), MAX_DIAGNOSTICS);
    let notice = "further new ones are not reported until the stylesheets change";
    assert!(
        first[MAX_DIAGNOSTICS - 1]
            .diagnostic
            .message
            .contains(notice),
        "{first:?}"
    );
    assert_eq!(first[MAX_DIAGNOSTICS - 1].origin, StyleOrigin::Document);
    assert!(
        first[..MAX_DIAGNOSTICS - 1]
            .iter()
            .all(|d| !d.diagnostic.message.contains(notice))
    );
    // A new problem is not reported while the sheets stay.
    let a = document.dom().element_by_id("a").unwrap();
    document
        .dom_mut()
        .set_attribute(a, "style", "padding-left: var(--new)")
        .unwrap();
    assert_eq!(document.update_styles(), Vec::new());
    document.set_sheets(vec![sheet(&css)]);
    let again = document.update_styles();
    assert!(
        again
            .iter()
            .any(|d| d.diagnostic.message.contains("`padding-left`")),
        "{again:?}"
    );
}

#[test]
fn the_update_that_fills_the_remembered_diagnostics_says_so_once_after_its_own() {
    let style = |element: usize, names: &[&str]| -> String {
        names
            .iter()
            .map(|name| format!("x{element}{name}: 1"))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let body: String = (0..1000)
        .map(|i| format!("<p style=\"{}\"></p>", style(i, &["a", "b", "c", "d"])))
        .collect();
    let (mut document, first) = styled("", &body);
    assert!(
        first[MAX_DIAGNOSTICS - 1]
            .diagnostic
            .message
            .contains("left out")
    );
    // 4,000 diagnostics are remembered. 96 more fill the set, and the next 4
    // are left out.
    let elements: Vec<NodeId> = document
        .dom()
        .children(document.dom().body().unwrap())
        .take(100)
        .collect();
    let restyle = |document: &mut Document, name: &str| {
        for (i, &element) in elements.iter().enumerate() {
            let text = style(i, &[name]);
            document
                .dom_mut()
                .set_attribute(element, "style", &text)
                .unwrap();
        }
        document.update_styles()
    };
    let second = restyle(&mut document, "e");
    assert_eq!(second.len(), MAX_REPORTED - 4000 + 1, "{second:?}");
    let last = &second[second.len() - 1];
    assert_eq!(last.origin, StyleOrigin::Document);
    assert!(
        last.diagnostic
            .message
            .contains("not reported until the stylesheets change")
    );
    assert!(
        second[..second.len() - 1]
            .iter()
            .all(|d| matches!(d.origin, StyleOrigin::StyleAttribute(_)))
    );
    assert_eq!(restyle(&mut document, "f"), Vec::new());
}

#[test]
fn sheets_set_again_report_their_diagnostics_again() {
    let css = "#a { color: var(--none) }";
    let (mut document, first) = styled(css, "<p id=\"a\"></p>");
    assert_eq!(first.len(), 1, "{first:?}");
    document.set_sheets(vec![sheet(css)]);
    assert_eq!(document.update_styles(), first);
}
