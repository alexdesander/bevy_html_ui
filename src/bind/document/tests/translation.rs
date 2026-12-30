//! `t()` with a translator of the game.

use super::*;
use crate::{test_support::OneText, translation::Translator};

#[test]
fn translations_follow_the_revision_and_the_identity_of_the_translator() {
    let mut document = bound("<p id=a>{{t('id', n: n)}}</p><p id=b>{{n}}</p>");
    let sources = TestSources::with("n", 7_u32);
    let first = OneText::new("One ");
    document.set_translator(Some(first.clone()));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "a"), "One 7");

    let before = document.work().evaluated;
    document.set_translator(Some(first.clone()));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(document.work().evaluated, before);

    first.set("Two ");
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "a"), "Two 7");
    assert_eq!(document.work().evaluated, before + 1);

    // Another translator counts as a change, also with the same revision.
    let second = OneText::new("");
    second.set("Three ");
    assert_eq!(first.revision(), second.revision());
    document.set_translator(Some(second));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "a"), "Three 7");
    assert_eq!(document.work().evaluated, before + 2);
}

#[test]
fn a_missing_translator_and_a_missing_message_are_reported_at_the_call() {
    let sources = TestSources::with("p", player());
    let html = source("<p id=a>{{t('missing')}}</p>");
    let mut document = bound_source(&html);
    for (translator, message) in [
        (None, "`t()` needs a translator"),
        (Some(OneText::new("")), "no text for `missing`"),
    ] {
        document.set_translator(translator.map(|translator| translator as _));
        let reports = apply(&mut document, &sources);
        assert_eq!(reports.len(), 1);
        assert!(reports[0].message.contains(message), "{reports:?}");
        assert_eq!(reports[0].location, find(&html, "{{t(", 0));
        assert_eq!(text(&document, "a"), "");
    }

    let mut document =
        bound("<p>{{t(1)}}</p><p>{{t('id', n: null)}}</p><p>{{t('id', n: p.items)}}</p>");
    document.set_translator(Some(OneText::new("Test")));
    let reports = apply(&mut document, &sources);
    assert_eq!(reports.len(), 3);
    assert!(reports[0].message.contains("string"));
    assert!(reports[1].message.contains("byte 8"));
    assert!(reports[2].message.contains("list"));
}

#[test]
fn duplicate_translation_arguments_and_translated_writes_report_their_positions() {
    let html = source(
        r#"<p>{{t('id', n: 1, 'n': 2)}}</p><input data-value="t('name')"><input type="checkbox" data-checked="flags[t('key')]"><div data-for="row : lists[t('key')]"><input data-value="row.name"></div>"#,
    );
    let mut document = bound_source(&html);
    let lists = HashMap::from([("a".to_owned(), vec![Item::default()])]);
    let sources = TestSources::with("lists", lists);
    document.set_translator(Some(OneText::new("a")));
    let reports = apply(&mut document, &sources);
    assert_eq!(reports.len(), 4, "{reports:?}");
    for (report, token) in reports
        .iter()
        .zip(["'n'", "t('name')", "t('key')", "row.name"])
    {
        assert_eq!(report.location, find(&html, token, 0));
    }
}
