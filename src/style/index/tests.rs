//! Tests of the rule index.

use super::*;
use crate::{
    css::{PropertyValue, values::Image},
    html,
    limits::MAX_KEYFRAMES_RULES,
    test_support::sheet,
};

fn keyframes<'a>(index: &'a RuleIndex, name: &str) -> Option<&'a KeyframesRule> {
    index.keyframes_in(name).map(|(rule, _)| rule)
}

fn viewport(width: f32) -> Viewport {
    Viewport {
        width,
        height: 600.0,
        scale: 1.0,
    }
}

/// Chromium 158 animates with the last `@keyframes` of a name (recorded
/// with a 0 s animation that fills forwards).
#[test]
fn the_last_keyframes_of_a_name_whose_media_applies_wins() {
    let entries = [
        sheet("@keyframes k { from { top: 0 } } @keyframes other { }"),
        sheet(
            "@keyframes k { to { left: 0 } } \
             @media (min-width: 500px) { @keyframes k { 50% { right: 0 } } }",
        ),
    ];
    let mut index = RuleIndex::new(&entries);
    let offsets = |index: &RuleIndex| keyframes(index, "k").unwrap().frames[0].offsets.clone();
    index.activate(&viewport(800.0));
    assert_eq!(offsets(&index), [0.5]);
    assert!(index.activate(&viewport(400.0)));
    assert_eq!(offsets(&index), [1.0]);
    assert!(keyframes(&index, "K").is_none());
    assert!(keyframes(&index, "missing").is_none());
    assert!(keyframes(&index, "other").is_some());
    assert!(index.keyframes_left_out.is_none());
}

#[test]
fn keyframes_past_the_document_limit_are_left_out_at_the_first_one() {
    let css: String = (0..=MAX_KEYFRAMES_RULES)
        .map(|number| format!("@keyframes k{number} {{ }}\n"))
        .collect();
    let index = RuleIndex::new(&[sheet(&css)]);
    assert!(keyframes(&index, &format!("k{}", MAX_KEYFRAMES_RULES - 1)).is_some());
    assert!(keyframes(&index, &format!("k{MAX_KEYFRAMES_RULES}")).is_none());
    let (origin, location) = index.keyframes_left_out.unwrap();
    assert_eq!(origin, StyleOrigin::Sheet(0));
    assert_eq!(location.line, MAX_KEYFRAMES_RULES as u32 + 1);
}

#[test]
fn starting_style_rules_go_to_their_own_index_with_their_media() {
    let entries = [sheet(
        "p { top: 0 } @starting-style { p { left: 0 } } \
         @media (min-width: 500px) { @starting-style { q { right: 0 } } } \
         a { bottom: 0; @starting-style { color: red } }",
    )];
    let mut index = RuleIndex::new(&entries);
    let author = |index: &RuleIndex| {
        index
            .rules
            .iter()
            .filter(|rule| rule.origin == Origin::Author)
            .map(|rule| rule.declarations.declarations[0].property.name().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(author(&index), ["top", "bottom"]);
    let starting = index.starting_style().unwrap();
    assert_eq!(author(starting), ["left", "right", "color"]);
    // Chromium 158 orders them with the other rules: one before a rule
    // of the same specificity loses to it (recorded).
    let top = index.rules.len() as u32 - 2;
    assert_eq!(starting.after, [top + 1, top + 1, top + 2]);
    assert!(starting.applies(0) && starting.applies(1) && starting.applies(2));
    index.activate(&viewport(400.0));
    let starting = index.starting_style().unwrap();
    assert!(starting.applies(0) && !starting.applies(1) && starting.applies(2));
    assert!(
        RuleIndex::new(&[sheet("p { top: 0 }")])
            .starting_style()
            .is_none()
    );
}

/// Chromium 158 animates by a `@keyframes` in `@starting-style`
/// (recorded with a paused animation).
#[test]
fn keyframes_in_starting_style_are_filed_with_the_others_in_order() {
    let mut index = RuleIndex::new(&[sheet(
        "@keyframes k { from { top: 0 } } \
         @starting-style { @media (min-width: 500px) { @keyframes k { to { top: 0 } } } \
         p { left: 0 } }",
    )]);
    index.activate(&viewport(800.0));
    assert_eq!(keyframes(&index, "k").unwrap().frames[0].offsets, [1.0]);
    index.activate(&viewport(400.0));
    assert_eq!(keyframes(&index, "k").unwrap().frames[0].offsets, [0.0]);
    assert!(index.starting_style().unwrap().keyframes.is_empty());
}

#[test]
fn urls_in_starting_style_rules_are_relative_to_their_sheet() {
    let mut entries = [
        sheet("@starting-style { p { background-image: url(a.png) } }"),
        sheet("@starting-style { q { background-image: url(b.png) } }"),
    ];
    entries[0].base = ImageBase::Sheet("one/a.css".into());
    entries[1].base = ImageBase::Sheet("two/b.css".into());
    let index = RuleIndex::new(&entries);
    let bases: Vec<ImageBase> = index
        .starting_style()
        .unwrap()
        .rules
        .iter()
        .map(|rule| match &rule.declarations.declarations[0].value {
            Declared::Value(PropertyValue::Images(layers)) => match &layers[0] {
                Image::Url { source, .. } => source.base.clone(),
                image => panic!("{image:?}"),
            },
            value => panic!("{value:?}"),
        })
        .collect();
    assert_eq!(
        bases,
        [
            ImageBase::Sheet("one/a.css".into()),
            ImageBase::Sheet("two/b.css".into())
        ]
    );
}

#[test]
fn an_element_gets_only_the_selectors_its_id_classes_and_tag_can_match() {
    let entries = [sheet(
        "#a, .b {} p.c {} div#d.e {} * {} .x > span {} :is(p) {} q {}",
    )];
    let index = RuleIndex::new(&entries);
    let author = index
        .rules
        .iter()
        .position(|rule| rule.origin == Origin::Author)
        .unwrap() as u32;
    let dom = html::parse(
        "<!DOCTYPE html><html><head></head><body><p id=\"a\" class=\"c b\"></p></body></html>",
    )
    .unwrap()
    .dom;
    let p = dom.body().and_then(|body| dom.first_child(body)).unwrap();
    let mut out = Vec::new();
    index.candidates(&dom, p, None, &mut out);
    let mut found: Vec<(u32, u32)> = out
        .iter()
        .filter(|candidate| candidate.rule >= author)
        .map(|candidate| (candidate.rule - author, candidate.selector))
        .collect();
    found.sort();
    // `#a`, `.b`, `p.c` (filed under `.c`), `*`, `:is(p)`; not `div#d.e`,
    // `.x > span` or `q`.
    assert_eq!(found, [(0, 0), (0, 1), (1, 0), (3, 0), (5, 0)]);
}
