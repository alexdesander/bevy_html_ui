//! Which declaration wins, and how its value is computed.

use super::*;
use crate::css::MediaQueryList;

#[test]
fn author_rules_win_over_the_default_stylesheet() {
    let (document, _) = styled(
        "p { margin-top: 1px; } h1 { font-weight: 300 }",
        "<p id=\"p\"></p><h1 id=\"h\"></h1><p id=\"q\" class=\"x\"></p>",
    );
    assert_eq!(value(&document, "p", "margin-top"), "1px");
    assert_eq!(value(&document, "p", "margin-bottom"), "16px");
    assert_eq!(value(&document, "h", "font-weight"), "300");
    assert_eq!(value(&document, "h", "font-size"), "32px");
}

#[test]
fn specificity_then_source_order_decide_between_rules() {
    let (document, _) = styled(
        "#a { color: rgb(1, 0, 0) } p.b { color: rgb(2, 0, 0) } .b { color: rgb(3, 0, 0) } \
         p { color: rgb(4, 0, 0) } .c { color: rgb(5, 0, 0) } .d { color: rgb(6, 0, 0) } \
         :is(#e, div) { color: rgb(7, 0, 0) } :where(#e) { color: rgb(8, 0, 0) }",
        "<p id=\"a\" class=\"b\"></p><p id=\"b\" class=\"b\"></p><p id=\"c\" class=\"d c\"></p>\
         <p id=\"e\"></p>",
    );
    assert_eq!(value(&document, "a", "color"), "rgb(1, 0, 0)");
    assert_eq!(value(&document, "b", "color"), "rgb(2, 0, 0)");
    assert_eq!(value(&document, "c", "color"), "rgb(6, 0, 0)");
    assert_eq!(value(&document, "e", "color"), "rgb(7, 0, 0)");
}

#[test]
fn the_style_attribute_wins_over_rules_unless_they_are_important() {
    let (document, _) = styled(
        "#a { color: rgb(1, 0, 0); padding-left: 1px !important } \
         p { background-color: rgb(2, 0, 0) !important }",
        "<p id=\"a\" style=\"color: rgb(3, 0, 0); padding-left: 4px; \
         background-color: rgb(5, 0, 0) !important\"></p>",
    );
    assert_eq!(value(&document, "a", "color"), "rgb(3, 0, 0)");
    assert_eq!(value(&document, "a", "padding-left"), "1px");
    assert_eq!(value(&document, "a", "background-color"), "rgb(5, 0, 0)");
}

#[test]
fn inherited_properties_follow_the_parent_and_the_others_start_initial() {
    let (document, _) = styled(
        "#p { color: rgb(1, 2, 3); font-weight: 700; padding-left: 5px; \
         background-color: rgb(4, 5, 6) }",
        "<div id=\"p\"><span id=\"c\"></span></div>",
    );
    assert_eq!(value(&document, "c", "color"), "rgb(1, 2, 3)");
    assert_eq!(value(&document, "c", "font-weight"), "700");
    assert_eq!(value(&document, "c", "padding-left"), "0px");
    assert_eq!(
        value(&document, "c", "background-color"),
        "rgba(0, 0, 0, 0)"
    );
}

#[test]
fn inherit_initial_and_unset_take_the_parents_or_the_initial_value() {
    let (document, _) = styled(
        "#p { color: rgb(1, 2, 3); padding-left: 5px } \
         #i { padding-left: inherit } #n { color: initial } \
         #u { color: unset; padding-left: unset }",
        "<div id=\"p\"><p id=\"i\"></p><p id=\"n\"></p><p id=\"u\"></p></div>",
    );
    assert_eq!(value(&document, "i", "padding-left"), "5px");
    assert_eq!(value(&document, "n", "color"), "rgb(0, 0, 0)");
    assert_eq!(value(&document, "u", "color"), "rgb(1, 2, 3)");
    assert_eq!(value(&document, "u", "padding-left"), "0px");
}

#[test]
fn em_on_font_size_is_the_parents_and_elsewhere_the_elements_own() {
    let (document, _) = styled(
        "body { font-size: 10px } #a { font-size: 2em; padding-left: 1em } \
         #b { font-size: 150%; margin-left: 0.5em } #c { font-size: smaller }",
        "<div id=\"a\"><div id=\"b\"><div id=\"c\"></div></div></div>",
    );
    assert_eq!(value(&document, "a", "font-size"), "20px");
    assert_eq!(value(&document, "a", "padding-left"), "20px");
    assert_eq!(value(&document, "b", "font-size"), "30px");
    assert_eq!(value(&document, "b", "margin-left"), "15px");
    assert_eq!(value(&document, "c", "font-size"), "25px");
}

#[test]
fn rem_is_the_root_font_size_and_on_the_root_the_initial_one() {
    let (document, _) = styled(
        "html { font-size: 2rem; padding-left: 1rem } body { font-size: 5px } \
         #a { padding-left: 1rem; font-size: 0.5rem }",
        "<p id=\"a\"></p>",
    );
    let html = document.dom().document_element().unwrap();
    let root = document.style(html).unwrap();
    assert_eq!(root.font_size, 32.0);
    assert_eq!(root.get(&PropertyId::PaddingLeft).to_css(), "32px");
    assert_eq!(value(&document, "a", "padding-left"), "32px");
    assert_eq!(value(&document, "a", "font-size"), "16px");
}

#[test]
fn viewport_units_and_media_queries_follow_set_viewport() {
    let (mut document, _) = styled(
        "#a { padding-left: 10vw; padding-top: 10vh; margin-left: 1vmin; margin-right: 1vmax } \
         @media (min-width: 700px) { #a { color: rgb(1, 0, 0) } }",
        "<p id=\"a\"></p>",
    );
    assert_eq!(value(&document, "a", "padding-left"), "80px");
    assert_eq!(value(&document, "a", "padding-top"), "60px");
    assert_eq!(value(&document, "a", "margin-left"), "6px");
    assert_eq!(value(&document, "a", "margin-right"), "8px");
    assert_eq!(value(&document, "a", "color"), "rgb(1, 0, 0)");
    document.set_viewport(Viewport {
        width: 400.0,
        height: 1000.0,
        scale: 1.0,
    });
    document.update_styles();
    assert_eq!(value(&document, "a", "padding-left"), "40px");
    assert_eq!(value(&document, "a", "padding-top"), "100px");
    assert_eq!(value(&document, "a", "margin-left"), "4px");
    assert_eq!(value(&document, "a", "margin-right"), "10px");
    assert_eq!(value(&document, "a", "color"), "rgb(0, 0, 0)");
}

#[test]
fn calc_resolves_its_lengths_and_keeps_a_percentage() {
    let (document, _) = styled(
        "body { font-size: 10px } \
         #a { padding-left: calc(1em + 2px); flex-basis: calc(50% + 1em - 2px); \
         padding-right: calc(10px - 2em); margin-left: calc(10px - 2em); \
         line-height: calc(50% + 1px) }",
        "<p id=\"a\"></p>",
    );
    assert_eq!(value(&document, "a", "padding-left"), "12px");
    assert_eq!(value(&document, "a", "flex-basis"), "calc(50% + 8px)");
    assert_eq!(value(&document, "a", "padding-right"), "0px");
    assert_eq!(value(&document, "a", "margin-left"), "-10px");
    assert_eq!(value(&document, "a", "line-height"), "6px");
}

#[test]
fn a_sheet_applies_only_where_all_its_conditions_match() {
    let mut document = Document::new(
        html::parse("<!DOCTYPE html><html><head></head><body></body></html>")
            .unwrap()
            .dom,
    );
    let query = |text: &str| MediaQueryList::parse(text, Location::START).0;
    let mut entry = sheet("body { color: rgb(1, 0, 0) }");
    entry.conditions = vec![query("(min-width: 100px)"), query("(max-width: 500px)")];
    document.set_sheets(vec![entry]);
    let body = document.dom().body().unwrap();
    let color = |document: &Document| document.style(body).unwrap().color;
    for (width, matched) in [(50.0, false), (300.0, true), (600.0, false)] {
        document.set_viewport(Viewport {
            width,
            height: 100.0,
            scale: 1.0,
        });
        document.update_styles();
        let expected = if matched {
            crate::css::values::Color::Rgba {
                r: 1,
                g: 0,
                b: 0,
                a: 255,
            }
        } else {
            crate::css::values::Color::BLACK
        };
        assert_eq!(color(&document), expected, "{width}");
    }
}

#[test]
fn a_rule_counts_with_the_most_specific_of_its_selectors_that_match() {
    let (document, _) = styled(
        "p, #a { color: rgb(1, 0, 0) } .x { color: rgb(2, 0, 0) } \
         P.X { padding-left: 1px } .x.x { padding-left: 2px }",
        "<p id=\"a\" class=\"x x\"></p>",
    );
    // `#a` beats `.x`, which comes later; `P` is `p`, and `.x.x` beats `p.x`.
    assert_eq!(value(&document, "a", "color"), "rgb(1, 0, 0)");
    assert_eq!(value(&document, "a", "padding-left"), "2px");
}

#[test]
fn nested_media_rules_apply_only_where_every_enclosing_query_matches() {
    let mut document = Document::new(
        html::parse("<!DOCTYPE html><html><head></head><body></body></html>")
            .unwrap()
            .dom,
    );
    let mut conditioned = sheet("@media (max-width: 500px) { body { padding-left: 1px } }");
    conditioned.conditions = vec![MediaQueryList::parse("(min-width: 100px)", Location::START).0];
    document.set_sheets(vec![
        sheet(
            "@media (min-width: 100px) { @media (max-width: 500px) { \
             body { color: rgb(1, 0, 0) } } }",
        ),
        conditioned,
    ]);
    let body = document.dom().body().unwrap();
    let property = |document: &Document, name: &str| {
        document
            .style(body)
            .unwrap()
            .get(&PropertyId::from_name(name).unwrap())
            .to_css()
    };
    for (width, matched) in [(50.0, false), (300.0, true), (600.0, false)] {
        document.set_viewport(Viewport {
            width,
            height: 100.0,
            scale: 1.0,
        });
        document.update_styles();
        let (color, padding) = if matched {
            ("rgb(1, 0, 0)", "1px")
        } else {
            ("rgb(0, 0, 0)", "0px")
        };
        assert_eq!(property(&document, "color"), color, "{width}");
        assert_eq!(property(&document, "padding-left"), padding, "{width}");
    }
}
