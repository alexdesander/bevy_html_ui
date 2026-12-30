//! The matching rules that the inspector shows.

use super::*;
use crate::dump;

#[test]
fn debug_rules_show_authored_text_and_match_cascade_precedence() {
    use crate::{Specificity, StyleOrigin};
    let (mut doc, mut fonts, _) = updated(
        "",
        "<div id=a class=x style='color: red; bad: 0; padding: 1px ! IMPORTANT'></div>",
    );
    doc.set_sheets(vec![
        sheet(".x { color: green !important }\n  div, #never.x, body >\n#a, .x { margin: 1px 2px; --a: blue }"),
        sheet("@starting-style { #a { color: red } } .x { color: blue } div { opacity: 1 } #a::before { content: 'ok' } @media (max-width: 20px) { #a { color: pink } }"),
    ]);
    doc.update(&mut fonts.env());
    let a = doc.dom().element_by_id("a").unwrap();
    let rules = doc.matched_rules(a, None);
    let selectors: Vec<_> = rules.iter().map(|r| r.selector.as_str()).collect();
    assert_eq!(
        selectors,
        ["element.style", "body >\n#a", ".x", ".x", "div", "div"]
    );
    assert_eq!(rules[0].specificity, None);
    assert_eq!(rules[0].location, None);
    assert_eq!(rules[0].origin, StyleOrigin::StyleAttribute(a));
    assert_eq!(rules[0].declarations.len(), 2);
    assert_eq!(rules[0].declarations[1].text, "padding: 1px");
    assert!(rules[0].declarations[1].important);
    assert_eq!(rules[1].specificity, Some(Specificity::new(1, 0, 1)));
    assert_eq!(rules[1].location, Some(Location { line: 2, column: 3 }));
    assert_eq!(rules[1].declarations[0].text, "margin: 1px 2px");
    assert_eq!(rules[1].declarations.len(), 2);
    assert_eq!(rules[2].origin, StyleOrigin::Sheet(1));
    assert!(rules[3].declarations[0].important);
    assert_eq!(rules[5].origin, StyleOrigin::UserAgent);
    assert_eq!(rules[5].location, None);
    let before = Some(PseudoElement::Before);
    let pseudo = doc.matched_rules(a, before);
    assert_eq!(pseudo.len(), 1);
    assert_eq!(pseudo[0].selector, "#a::before");
    let styles = dump::element_styles(&doc, a, None);
    assert_eq!(styles.lines().count(), PropertyId::LONGHANDS.len() + 2);
    assert!(styles.contains("  | --a: blue\n"));
    assert!(dump::element_styles(&doc, a, before).starts_with("div#a::before\n"));
    let dump = dump::matched_rules(&doc, a, None);
    assert!(dump.contains("body > #a (1,0,1) sheet 0:2:3"));
    assert!(dump.contains("  | padding: 1px !important;"));
}

#[test]
fn debug_rule_limit_counts_the_style_attribute_and_all_sheets() {
    use crate::{StyleOrigin, limits::MAX_MATCHED_RULES};
    let (mut doc, _, _) = updated("", "<span id=a style='color: red'></span>");
    let css = "span { color: green }".repeat(MAX_MATCHED_RULES / 2 + 1);
    doc.set_sheets(vec![sheet(&css), sheet(&css)]);
    doc.update_styles();
    let a = doc.dom().element_by_id("a").unwrap();
    let rules = doc.matched_rules(a, None);
    assert_eq!(rules.len(), MAX_MATCHED_RULES);
    assert_eq!(rules[1].origin, StyleOrigin::Sheet(1));
    assert_eq!(rules.last().unwrap().origin, StyleOrigin::Sheet(0));
    assert!(dump::matched_rules(&doc, a, None).ends_with("and 3 more\n"));
}

#[test]
fn debug_rules_slice_their_text_past_a_byte_order_mark_and_follow_states_and_nested_blocks() {
    let (mut doc, mut fonts, _) = updated("", "<p id=a class=x>a</p>");
    doc.set_sheets(vec![sheet(
        "\u{FEFF}/* ü */ @media (min-width: 10px) {\n  p:hover { color: red }\n}\n\
         /* é */ .x { --m: 2px; margin: var(--m) 1px; color: /* c */ blue; \
         @starting-style { opacity: 0 } padding: 1px }",
    )]);
    doc.update(&mut fonts.env());
    let a = doc.dom().element_by_id("a").unwrap();
    let text = |rules: &[crate::MatchedRule]| {
        rules
            .iter()
            .filter(|rule| rule.origin != crate::StyleOrigin::UserAgent)
            .map(|rule| {
                let declarations: Vec<_> = rule
                    .declarations
                    .iter()
                    .map(|declaration| declaration.text.as_str())
                    .collect();
                (rule.selector.clone(), declarations.join("; "))
            })
            .collect::<Vec<_>>()
    };
    let x = [
        (".x".to_owned(), "padding: 1px".to_owned()),
        (
            ".x".to_owned(),
            "--m: 2px; margin: var(--m) 1px; color: /* c */ blue".to_owned(),
        ),
    ];
    assert_eq!(text(&doc.matched_rules(a, None)), x);
    doc.dom_mut()
        .set_state(a, ElementState::HOVER, true)
        .unwrap();
    doc.update(&mut fonts.env());
    let rules = doc.matched_rules(a, None);
    assert_eq!(
        text(&rules)[0],
        ("p:hover".to_owned(), "color: red".to_owned())
    );
    assert_eq!(text(&rules)[1..], x);
    assert_eq!(rules[0].location, Some(Location { line: 2, column: 3 }));
    assert_eq!(rules[1].location, rules[2].location);
    assert!(
        dump::matched_rules(&doc, a, None)
            .starts_with("p:hover (0,1,1) sheet 0:2:3\n  | color: red;\n")
    );
}

#[test]
fn debug_rule_limit_holds_exactly_the_limit_without_a_count() {
    use crate::limits::MAX_MATCHED_RULES;
    let (mut doc, _, _) = updated("", "<span id=a style='color: red'></span>");
    let a = doc.dom().element_by_id("a").unwrap();
    let defaults = doc
        .matched_rules(a, None)
        .iter()
        .filter(|rule| rule.origin == crate::StyleOrigin::UserAgent)
        .count();
    doc.set_sheets(vec![sheet(
        &"span { color: green }".repeat(MAX_MATCHED_RULES - 1 - defaults),
    )]);
    doc.update_styles();
    assert_eq!(doc.matched_rules(a, None).len(), MAX_MATCHED_RULES);
    assert!(!dump::matched_rules(&doc, a, None).contains("more"));
}
