//! Custom properties and `var()`.

use super::*;
use crate::{
    ImageBase,
    css::{Rule, SheetEntry, Stylesheet},
};
use std::sync::Arc;

#[test]
fn custom_properties_inherit_and_var_falls_back_where_one_has_no_value() {
    let (document, diagnostics) = styled(
        ":root { --c: rgb(1, 2, 3); --w: 4px } #o { --c: rgb(5, 6, 7) } \
         p { color: var(--c); padding-left: var(--w); margin-left: var(--none, var(--w)) } \
         #f { color: var(--none, rgb(8, 9, 10)) } #i { --c: initial; color: var(--c, rgb(11, 0, 0)) }",
        "<p id=\"a\"></p><div id=\"o\"><p id=\"b\"></p></div><p id=\"f\"></p><p id=\"i\"></p>",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(value(&document, "a", "color"), "rgb(1, 2, 3)");
    assert_eq!(value(&document, "a", "padding-left"), "4px");
    assert_eq!(value(&document, "a", "margin-left"), "4px");
    assert_eq!(value(&document, "b", "color"), "rgb(5, 6, 7)");
    assert_eq!(value(&document, "f", "color"), "rgb(8, 9, 10)");
    assert_eq!(value(&document, "i", "color"), "rgb(11, 0, 0)");
    assert_eq!(value(&document, "b", "--w"), "4px");
    assert_eq!(value(&document, "i", "--c"), "");
}

#[test]
fn a_var_cycle_makes_its_properties_invalid_at_computed_value_time() {
    let (document, diagnostics) = styled(
        "body { color: rgb(1, 1, 1) } \
         #a { --a: var(--b); --b: var(--a); --c: var(--a, 2px); color: var(--a, rgb(3, 3, 3)); \
         padding-left: var(--c) } \
         #s { --s: var(--s); color: var(--s) }",
        "<p id=\"a\"></p><p id=\"s\"></p>",
    );
    assert_eq!(value(&document, "a", "--a"), "");
    assert_eq!(value(&document, "a", "--b"), "");
    assert_eq!(value(&document, "a", "color"), "rgb(3, 3, 3)");
    assert_eq!(value(&document, "a", "padding-left"), "2px");
    // The value is invalid at computed-value time, so `color` inherits.
    assert_eq!(value(&document, "s", "color"), "rgb(1, 1, 1)");
    let cycles = diagnostics
        .iter()
        .filter(|d| d.diagnostic.message.contains("part of a `var()` cycle"))
        .count();
    assert_eq!(cycles, 3, "{diagnostics:?}");
}

#[test]
fn a_value_invalid_after_substitution_is_inherited_or_initial() {
    let (document, diagnostics) = styled(
        "body { color: rgb(1, 1, 1); padding-left: 2px } :root { --len: 12px; --word: x } \
         #a { color: var(--len); padding-left: var(--word); margin: var(--word) }",
        "<p id=\"a\"></p>",
    );
    assert_eq!(value(&document, "a", "color"), "rgb(1, 1, 1)");
    assert_eq!(value(&document, "a", "padding-left"), "0px");
    assert_eq!(value(&document, "a", "margin-top"), "0px");
    let messages: Vec<&str> = diagnostics
        .iter()
        .map(|d| d.diagnostic.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "`color` is invalid after `var()` substitution, so it is unset",
            "`margin` is invalid after `var()` substitution, so it is unset",
            "`padding-left` is invalid after `var()` substitution, so it is unset",
        ]
    );
    // At the declaration, in the sheet.
    assert_eq!(diagnostics[0].origin, StyleOrigin::Sheet(0));
    assert_eq!(
        diagnostics[0].diagnostic.location,
        Location {
            line: 1,
            column: 87
        }
    );
}

#[test]
fn a_declaration_with_var_is_computed_for_each_set_of_custom_properties() {
    // The elements alternate between two sets, and `em` differs too.
    let (document, diagnostics) = styled(
        ":root { --pad: 1em; --line: rgb(1, 1, 1) } .x { --line: rgb(2, 2, 2) } \
         .big { font-size: 20px } \
         p, span { border: 1px solid var(--line); padding: var(--pad) 2px; color: var(--line) }",
        "<p id=\"a\"></p><div class=\"x\"><p id=\"b\" class=\"big\"></p></div><p id=\"c\" class=\"big\"></p>\
         <div class=\"x\"><span id=\"d\"></span></div>",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let expected = [
        ("a", "rgb(1, 1, 1)", "16px"),
        ("b", "rgb(2, 2, 2)", "20px"),
        ("c", "rgb(1, 1, 1)", "20px"),
        ("d", "rgb(2, 2, 2)", "16px"),
    ];
    for (id, color, padding) in expected {
        assert_eq!(value(&document, id, "border-left-color"), color, "{id}");
        assert_eq!(value(&document, id, "color"), color, "{id}");
        assert_eq!(value(&document, id, "border-top-width"), "1px", "{id}");
        assert_eq!(value(&document, id, "padding-top"), padding, "{id}");
        assert_eq!(value(&document, id, "padding-right"), "2px", "{id}");
    }
}

#[test]
fn declarations_built_to_share_one_text_are_each_substituted_as_their_own_property() {
    let css = ":root { --size: 5px } p { width: var(--size); height: var(--size) }";
    let (mut parsed, _) = Stylesheet::parse(css, Location::START);
    let Some(Rule::Style(rule)) = parsed.rules.last_mut() else {
        panic!("the sheet ends with a style rule");
    };
    let declarations = &mut rule.declarations.declarations;
    declarations[1].value = declarations[0].value.clone();
    let (mut document, _) = styled("", "<p id=\"a\"></p>");
    document.set_sheets(vec![SheetEntry {
        sheet: Arc::new(parsed),
        conditions: Vec::new(),
        base: ImageBase::Document,
    }]);
    document.update_styles();
    assert_eq!(value(&document, "a", "width"), "5px");
    assert_eq!(value(&document, "a", "height"), "5px");
}

#[test]
fn a_css_wide_keyword_left_by_substitution_applies_to_a_custom_property() {
    let (document, _) = styled(
        "body { --a: 1px; --b: 2px; --c: 3px } \
         #p { --a: var(--none, initial); --b: var(--none, inherit); --c: var(--none, unset); \
         --d: var(--none, inherit); padding-left: var(--a, 4px); padding-right: var(--d, 5px) }",
        "<p id=\"p\"></p>",
    );
    assert_eq!(value(&document, "p", "--a"), "");
    assert_eq!(value(&document, "p", "--b"), "2px");
    assert_eq!(value(&document, "p", "--c"), "3px");
    assert_eq!(value(&document, "p", "padding-left"), "4px");
    assert_eq!(value(&document, "p", "padding-right"), "5px");
}

#[test]
fn substitution_past_the_length_limit_is_invalid() {
    // Each level doubles the text: 2^14 times `abcd` is past 64 KiB.
    let mut css = String::from("#a { --v0: abcd;");
    for level in 1..=14 {
        let below = level - 1;
        css.push_str(&format!(" --v{level}: var(--v{below}) var(--v{below});"));
    }
    css.push_str(" padding-left: var(--v14, 3px); --ok: var(--v4) }");
    let (document, diagnostics) = styled(&css, "<p id=\"a\"></p>");
    assert_eq!(value(&document, "a", "padding-left"), "3px");
    assert_eq!(value(&document, "a", "--v14"), "");
    assert_eq!(value(&document, "a", "--ok").len(), 16 * 5 - 1);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.diagnostic.message.contains("longer than")),
        "{diagnostics:?}"
    );
}

#[test]
fn a_shorthand_with_var_resets_the_longhands_its_value_leaves_out() {
    let (document, diagnostics) = styled(
        "body { line-height: 30px; font-style: italic; font-size: 10px } \
         :root { --f: 2em serif } #a { font: var(--f); padding-left: 1em }",
        "<p id=\"a\"></p>",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(value(&document, "a", "font-size"), "20px");
    assert_eq!(value(&document, "a", "padding-left"), "20px");
    assert_eq!(value(&document, "a", "line-height"), "normal");
    assert_eq!(value(&document, "a", "font-style"), "normal");
}

#[test]
fn a_chain_of_a_thousand_custom_properties_resolves_in_either_declaration_order() {
    let mut declarations = vec![String::from("--v0: 1px")];
    declarations.extend((1..=1000).map(|level| format!("--v{level}: var(--v{})", level - 1)));
    declarations.push(String::from("padding-left: var(--v1000)"));
    in_either_order(&declarations, |document, diagnostics| {
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(value(document, "a", "--v1"), "1px");
        assert_eq!(value(document, "a", "--v1000"), "1px");
        assert_eq!(value(document, "a", "padding-left"), "1px");
    });
}

#[test]
fn a_cycle_invalidates_its_members_and_what_refers_to_them_without_a_fallback() {
    let mut declarations: Vec<String> = [
        "--v0: 1px",
        "--a: var(--b)",
        "--b: var(--c)",
        "--c: var(--a)",
        "--to-cycle: var(--a)",
        "--past-cycle: var(--b, 2px)",
        "padding-left: var(--c, 3px)",
        "padding-right: var(--to-cycle)",
    ]
    .map(String::from)
    .into();
    // The cycle sits in the middle of a long chain.
    declarations.extend((1..=500).map(|level| format!("--v{level}: var(--v{})", level - 1)));
    declarations.push(String::from("--v501: var(--v500) var(--a, 4px)"));
    in_either_order(&declarations, |document, diagnostics| {
        for name in ["--a", "--b", "--c", "--to-cycle"] {
            assert_eq!(value(document, "a", name), "", "{name}");
        }
        assert_eq!(value(document, "a", "--past-cycle"), "2px");
        assert_eq!(value(document, "a", "--v500"), "1px");
        assert_eq!(value(document, "a", "--v501"), "1px 4px");
        assert_eq!(value(document, "a", "padding-left"), "3px");
        assert_eq!(value(document, "a", "padding-right"), "0px");
        let cycle = diagnostics
            .iter()
            .filter(|d| d.diagnostic.message.contains("part of a `var()` cycle"))
            .count();
        assert_eq!(cycle, 3, "{diagnostics:?}");
    });
}

#[test]
fn cycles_through_fallbacks_and_self_references_are_cut_as_chromium_cuts_them() {
    // Each rule comes with what Chromium 158 gives for `--a --b --c` and
    // `padding-left`. `-` stands for no value.
    let cases = [
        (
            "--a: var(--a, 1px); padding-left: var(--a, 9px)",
            "- - - 9px",
        ),
        ("--x: 5px; --a: var(--x, var(--a))", "5px - - 0px"),
        (
            "--a: var(--none, var(--b)); --b: var(--a, 2px); padding-left: var(--b, 8px)",
            "- - - 8px",
        ),
        (
            "--a: var(--b); --b: var(--a); --c: var(--a, 7px)",
            "- - 7px 0px",
        ),
        (
            "--a: var(--b); --b: var(--c, var(--a)); --c: 1px",
            "1px 1px 1px 0px",
        ),
        ("--a: var(--b, var(--a)); --b: var(--a)", "- - - 0px"),
        (
            "--a: var(--b, var(--a)); --b: var(--c); --c: 1px",
            "1px 1px 1px 0px",
        ),
        ("--b: var(--none); --a: var(--b, var(--a))", "- - - 0px"),
        ("--a: var(--b, 1px) var(--a, 2px)", "- - - 0px"),
        (
            "--a: var(--b); --b: var(--c); --c: var(--d, 3px); --d: var(--b)",
            "- - - 0px",
        ),
        ("--a: var(--none, var(--a, 3px))", "- - - 0px"),
        (
            "--a: var(--b, x); --b: var(--a, y); --c: var(--b, z)",
            "- - z 0px",
        ),
    ];
    for (rule, expected) in cases {
        let declarations: Vec<String> = rule.split("; ").map(String::from).collect();
        in_either_order(&declarations, |document, _| {
            let found: Vec<String> = ["--a", "--b", "--c", "padding-left"]
                .map(|name| match value(document, "a", name) {
                    empty if empty.is_empty() => String::from("-"),
                    value => value,
                })
                .into();
            assert_eq!(found.join(" "), expected, "{rule}");
        });
    }
}

#[test]
fn a_thousand_properties_referring_to_one_long_value_all_resolve() {
    let long = "x".repeat(1000);
    let mut declarations = vec![format!("--long: var(--none, {long})")];
    declarations.extend((0..1000).map(|i| format!("--p{i}: var(--long)")));
    in_either_order(&declarations, |document, diagnostics| {
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        for i in [0, 500, 999] {
            assert_eq!(value(document, "a", &format!("--p{i}")), long, "{i}");
        }
    });
}

#[test]
fn a_value_referring_to_two_thousand_unresolved_properties_resolves_in_either_order() {
    // `--all` is resolved before the properties that refer to it. It must not
    // be read again for each of them.
    let refs: String = (0..2000).map(|i| format!("var(--p{i}) ")).collect();
    let mut declarations = vec![format!("--all: {refs}"), String::from("--one: 1px")];
    declarations.extend((0..2000).map(|i| format!("--p{i}: var(--one)")));
    in_either_order(&declarations, |document, diagnostics| {
        assert_eq!(exhausted(diagnostics), 0, "{diagnostics:?}");
        assert_eq!(value(document, "a", "--all"), ["1px"; 2000].join(" "));
    });
}

#[test]
fn two_thousand_fallbacks_taken_once_their_properties_turn_out_invalid_resolve_in_either_order() {
    // `--all` is read again once for each level of fallbacks, not for each
    // reference.
    let refs: String = (0..2000)
        .map(|i| format!("var(--p{i}, var(--q{i})) "))
        .collect();
    let mut declarations = vec![format!("--all: {refs}"), String::from("--one: 1px")];
    declarations.extend((0..2000).map(|i| format!("--p{i}: var(--none)")));
    declarations.extend((0..2000).map(|i| format!("--q{i}: var(--one)")));
    in_either_order(&declarations, |document, diagnostics| {
        assert_eq!(exhausted(diagnostics), 0, "{diagnostics:?}");
        assert_eq!(value(document, "a", "--all"), ["1px"; 2000].join(" "));
    });
}

#[test]
fn a_cycle_on_an_element_leaves_no_value_even_where_the_parent_has_one() {
    let (document, _) = styled(
        "#p { --a: 1px; --b: 2px } #a { --a: var(--b); --b: var(--a); padding-left: var(--a, 6px) } \
         #q { --a: 1px } #m { --b: var(--a) } #c { --a: var(--b, 2px); padding-left: var(--a) }",
        "<div id=\"p\"><p id=\"a\"></p></div><div id=\"q\"><div id=\"m\"><p id=\"c\"></p></div></div>",
    );
    assert_eq!(value(&document, "a", "--a"), "");
    assert_eq!(value(&document, "a", "--b"), "");
    assert_eq!(value(&document, "a", "padding-left"), "6px");
    // An inherited value is computed already, so a reference back to it is no
    // cycle.
    assert_eq!(value(&document, "c", "--a"), "1px");
    assert_eq!(value(&document, "c", "padding-left"), "1px");
}

#[test]
fn custom_property_names_are_case_sensitive_and_take_important() {
    let (document, _) = styled(
        ":root { --a: 1px; --A: 2px } #a { --b: 3px !important } #a { --b: 4px } \
         p { padding-left: var(--A); padding-right: var(--b) }",
        "<p id=\"a\" style=\"--b: 5px\"></p>",
    );
    assert_eq!(value(&document, "a", "padding-left"), "2px");
    assert_eq!(value(&document, "a", "padding-right"), "3px");
}

#[test]
fn a_style_attribute_with_var_and_important_beats_important_rules() {
    let (document, diagnostics) = styled(
        ":root { --c: rgb(1, 2, 3) } #a { color: rgb(9, 9, 9) !important }",
        "<p id=\"a\" style=\"color: var(--c) !important; padding-left: var(--none, 2px)\"></p>",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(value(&document, "a", "color"), "rgb(1, 2, 3)");
    assert_eq!(value(&document, "a", "padding-left"), "2px");
}
