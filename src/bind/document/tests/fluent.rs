//! `t()` in bindings and actions with messages in Fluent, and changes of the
//! catalog.

use std::sync::Arc;

use super::*;
use crate::translation::{Catalog, Language, LanguageSpec, Languages};

/// A catalog with the English `messages`.
fn english(messages: &str) -> Arc<Catalog> {
    let en = Language::parse("en").unwrap();
    let languages = Languages::new(LanguageSpec::new("en", "English")).file("ui.ftl");
    let (catalog, errors) =
        Catalog::from_files(languages, &en, &[(&en, "ui.ftl", messages)]).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    Arc::new(catalog)
}

#[test]
fn translations_follow_the_catalog_and_argument_sources_only() {
    let languages = Languages::new(LanguageSpec::new("en", "English"))
        .language(LanguageSpec::new("de", "German"))
        .file("ui.ftl");
    let en = Language::parse("en").unwrap();
    let de = Language::parse("de").unwrap();
    let (mut catalog, errors) = Catalog::from_files(
        languages,
        &en,
        &[
            (
                &en,
                "ui.ftl",
                "score = Score { $item-count }\nkey = en\ncolor = red",
            ),
            (
                &de,
                "ui.ftl",
                "score = Punkte { $item-count }\nkey = de\ncolor = blue",
            ),
        ],
    )
    .unwrap();
    assert!(errors.is_empty());
    let mut document = bound(
        r#"<p id="a" title="{{t('key')}}" data-attr-code="t('key')" data-class-active="t('key') == 'de'" data-style-color="t('color')" data-show="t('key') == 'en'">{{t(t, 'item-count': n)}}</p><i id="raw">{{n}}</i><b id="b" data-if="t('key') == 'de'">B</b>"#,
    );
    let mut sources = TestSources::with("n", 1234.5_f64);
    sources.set("t", "score".to_owned());
    let shown = Arc::new(catalog.clone());
    document.set_translator(Some(shown.clone()));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "a"), "Score 1,234.5");
    assert_eq!(attribute(&document, "a", "title"), Some("en"));
    assert_eq!(attribute(&document, "a", "code"), Some("en"));
    assert!(document.dom().element_by_id("b").is_none());
    let before = document.work().evaluated;
    document.set_translator(Some(shown));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(document.work().evaluated, before);
    catalog.set_active(&de).unwrap();
    document.set_translator(Some(Arc::new(catalog.clone())));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(document.work().evaluated - before, 7);
    assert_eq!(text(&document, "a"), "Punkte 1.234,5");
    assert_eq!(text(&document, "raw"), "1234.5");
    assert_eq!(attribute(&document, "a", "title"), Some("de"));
    assert_eq!(attribute(&document, "a", "code"), Some("de"));
    assert_eq!(attribute(&document, "a", "class"), Some("active"));
    let style = attribute(&document, "a", "style").unwrap();
    assert!(style.contains("color: blue") && style.contains("display: none"));
    assert_eq!(text(&document, "b"), "B");
    sources.set("n", 2000_u32);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "a"), "Punkte 2.000");
    assert!(
        catalog
            .insert_file(
                &de,
                "ui.ftl",
                "score = Neu { $item-count }\nkey = de\ncolor = red"
            )
            .is_empty()
    );
    document.set_translator(Some(Arc::new(catalog)));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "a"), "Neu 2.000");
}

#[test]
fn replacing_the_catalog_updates_nested_translations_without_running_the_list_again() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let mut formatters = Formatters::new();
    formatters.insert("counted", move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
        Ok(Value::Bool(true))
    });
    let mut document = bound(
        r#"<div id="list"><div data-for="bag : (true | counted) ? bags : null"><div data-if="bag.open"><span data-for="item : bag.items">{{t('label', name: item)}}</span><i>{{bag.name}}</i></div></div></div>"#,
    );
    let sources = TestSources::with(
        "bags",
        vec![Bag {
            name: "!".into(),
            open: true,
            items: vec!["a".into(), "b".into()],
        }],
    );
    document.set_translator(Some(english("label = A{ $name }")));
    assert_eq!(document.update_bindings(&sources, &formatters), []);
    assert_eq!(text(&document, "list"), "AaAb!");
    let before = document.work().evaluated;
    document.set_translator(Some(english("label = B{ $name }")));
    assert_eq!(document.update_bindings(&sources, &formatters), []);
    assert_eq!(document.work().evaluated - before, 2);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert_eq!(text(&document, "list"), "BaBb!");
}

#[test]
fn translations_in_loops_keep_lists_reached_by_key_index_or_formatter_without_running_them() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let listed: &'static Vec<String> = Box::leak(Box::new(vec!["e".into(), "f".into()]));
    let mut formatters = Formatters::new();
    formatters.insert("listed", move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
        Ok(Value::Data(listed))
    });
    let mut document = bound(
        r#"<div id="key"><i data-for="x : lists[k]">{{t('label', name: x)}}</i></div><div id="index"><i data-for="x : rows[n]">{{t('label', name: x)}}</i></div><div id="formatted"><i data-for="x : 1 | listed">{{t('label', name: x)}}{{s}}</i></div><div id="if"><i data-for="x : lists[k]" data-if="t('shown') == x">{{x}}</i></div>"#,
    );
    let mut sources = TestSources::with(
        "lists",
        HashMap::from([("a".to_owned(), vec!["a".to_owned(), "b".to_owned()])]),
    );
    sources.set("k", "a".to_owned());
    sources.set(
        "rows",
        vec![Vec::<String>::new(), vec!["c".into(), "d".into()]],
    );
    sources.set("n", 1_u32);
    sources.set("s", "-".to_owned());
    document.set_translator(Some(english("label = A{ $name }\nshown = a")));
    assert_eq!(document.update_bindings(&sources, &formatters), []);
    assert_eq!(text(&document, "key"), "AaAb");
    assert_eq!(text(&document, "index"), "AcAd");
    assert_eq!(text(&document, "formatted"), "Ae-Af-");
    assert_eq!(text(&document, "if"), "a");
    let before = document.work().evaluated;
    document.set_translator(Some(english("label = B{ $name }\nshown = b")));
    assert_eq!(document.update_bindings(&sources, &formatters), []);
    assert_eq!(text(&document, "key"), "BaBb");
    assert_eq!(text(&document, "index"), "BcBd");
    assert_eq!(text(&document, "formatted"), "Be-Bf-");
    assert_eq!(text(&document, "if"), "b");
    // Six translated texts, two conditions and the new copy's text.
    assert_eq!(document.work().evaluated - before, 9);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    sources.set("n", 0_u32);
    assert_eq!(document.update_bindings(&sources, &formatters), []);
    assert_eq!(text(&document, "index"), "");
    document.set_translator(Some(english("label = C{ $name }\nshown = b")));
    assert_eq!(document.update_bindings(&sources, &formatters), []);
    assert_eq!(text(&document, "index"), "");
    assert_eq!(text(&document, "key"), "CaCb");
    sources.set("s", "+".to_owned());
    assert_eq!(document.update_bindings(&sources, &formatters), []);
    assert_eq!(text(&document, "formatted"), "Ce+Cf+");
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[test]
fn actions_read_the_current_catalog_in_their_arguments_and_loop_scope() {
    use crate::{Button, Input, MemoryClipboard, OwnedValue, test_support::LayOut};
    let mut document = bound(
        r#"<div id="rows"><div data-for="item : lists[t('key')]" data-on-pointerdown="pick(t('label', name: item))">{{item}}</div></div>"#,
    );
    document.set_sheets(vec![sheet("body { margin: 0 } div { height: 40px }")]);
    document.set_viewport(Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    });
    let sources = TestSources::with(
        "lists",
        HashMap::from([
            ("a".to_owned(), vec!["A".to_owned()]),
            ("b".to_owned(), vec!["B".to_owned()]),
        ]),
    );
    document.set_translator(Some(english("key = a\nlabel = First { $name }")));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "rows"), "A");
    document.paint();
    document.set_translator(Some(english("key = b\nlabel = Second { $name }")));
    document.handle(
        Input::PointerDown {
            x: 5.0,
            y: 5.0,
            button: Button::Primary,
            clicks: 1,
        },
        &sources,
        &Formatters::new(),
        &mut MemoryClipboard::default(),
    );
    let actions = document.take_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].args, [OwnedValue::String("Second B".into())]);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(text(&document, "rows"), "B");
}

#[test]
fn a_missing_message_shows_its_id() {
    let mut document = bound("<p id=a>{{t('missing')}}</p>");
    document.set_translator(Some(english("other = Other")));
    assert_eq!(apply(&mut document, &TestSources::default()), []);
    assert_eq!(text(&document, "a"), "missing");
}
