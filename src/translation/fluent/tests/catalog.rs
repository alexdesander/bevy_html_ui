//! Lookup, arguments, fallback and warnings.

use super::*;

#[test]
fn arguments_replace_values_and_keep_exact_integers() {
    let mut args = Args::new().set("n", 1.5_f32);
    args.insert("n", 1_u64 << 53);
    assert_eq!(
        args.iter().collect::<Vec<_>>(),
        [("n", &ArgValue::Int(1 << 53))]
    );
    assert_eq!(ArgValue::from(-(1_i64 << 53)), ArgValue::Int(-(1 << 53)));
    for n in [(1_i64 << 53) + 1, -(1_i64 << 53) - 1] {
        assert_eq!(ArgValue::from(n), ArgValue::Float(n as f64));
    }
    assert_eq!(ArgValue::from(u128::MAX), ArgValue::Float(u128::MAX as f64));
}

#[test]
fn readiness_revisions_and_references_across_files() {
    fn shared<T: Send + Sync>() {}
    shared::<Catalog>();
    let languages = Languages::new(spec("en")).file("ui.ftl").file("main.ftl");
    let mut catalog = Catalog::new(languages.clone()).unwrap();
    assert_ne!(
        catalog.revision(),
        Catalog::new(languages).unwrap().revision()
    );
    let en = lang("en");
    let initial = catalog.revision();
    assert!(
        catalog
            .insert_file(
                &en,
                "ui.ftl",
                "play = { title }, { $name }!\n    .tip = { -game }"
            )
            .is_empty()
    );
    assert_ne!(catalog.revision(), initial);
    assert!(!catalog.ready());
    assert!(!catalog.has("play.tip"));
    assert_eq!(catalog.format("play", &Args::new()), "");
    assert!(catalog.insert_file(&en, "main.ftl", "-game = Stars\ntitle = { $new ->\n    [true] Start { -game }\n   *[false] Resume\n}").is_empty());
    catalog.mark_ready();
    assert!(catalog.has("play.tip"));
    assert!(!catalog.has("play.unknown"));
    assert_eq!(catalog.format("play.tip", &Args::new()), "Stars");
    let args = Args::new()
        .set("name", String::from("Sam"))
        .set("new", true);
    let mut out = "Game: ".to_string();
    catalog.format_into("play", &args, &mut out);
    assert_eq!(out, "Game: Start Stars, Sam!");
    let old = catalog.clone();
    catalog.remove_file(&en, "ui.ftl");
    assert_ne!(catalog.revision(), old.revision());
    assert!(!catalog.has("play"));
    assert!(old.has("play"));
}

#[test]
fn fallback_uses_the_first_clean_message_and_its_locale() {
    let languages = Languages::new(spec("ru"))
        .language(spec("en"))
        .language(spec("en-US"))
        .file("ui.ftl");
    let (mut catalog, errors) = Catalog::from_files(
        languages,
        &lang("en-US"),
        &[
            (
                &lang("en-US"),
                "ui.ftl",
                "a = { missing }\nb = { $who }!\nonly = US",
            ),
            (
                &lang("en"),
                "ui.ftl",
                "a = Parent\nb = Parent { missing }\nc = { $who }\nonly = English\n    .tip = Help",
            ),
            (
                &lang("ru"),
                "ui.ftl",
                "a = Source\nc = { $n ->\n    [few] { $n } яблока\n   *[other] Other\n}",
            ),
        ],
    )
    .unwrap();
    assert!(errors.is_empty());
    let args = Args::new().set("n", 1234);
    assert_eq!(catalog.format("a", &args), "Parent");
    assert_eq!(catalog.format("b", &args), "{$who}!");
    assert_eq!(catalog.format("c", &args), "1\u{a0}234 яблока");
    assert_eq!(catalog.format("nowhere", &args), "nowhere");
    assert!(catalog.has("only.tip"));
    assert_eq!(catalog.format("only.tip", &args), "Help");
    assert_eq!(catalog.format("only", &args), "US");
    let revision = catalog.revision();
    assert!(catalog.set_active(&lang("ja")).is_err());
    assert_eq!(catalog.active(), &lang("en-US"));
    catalog.set_active(&lang("en")).unwrap();
    assert_ne!(catalog.revision(), revision);
    assert_eq!(catalog.format("only", &args), "English");
}

#[test]
fn warnings_are_shared_across_clones_and_reset_only_for_reloaded_ids() {
    let text = r#"
bad = { $missing }
large = { NUMBER($n, minimumFractionDigits: 21) }
fraction = { NUMBER($n, maximumFractionDigits: 1.5) }
order = { NUMBER($n, minimumFractionDigits: 3, maximumFractionDigits: 1) }
group = { NUMBER($n, useGrouping: "sometimes") }
unknown = { NUMBER($n, style: "percent") }
literal = { NUMBER(1.25, maximumFractionDigits: 1) }
"#;
    let c = catalog("en", text);
    let mut next = c.clone();
    let args = Args::new().set("n", 1234.5);
    for snapshot in [&c, &next] {
        for id in ["large", "fraction", "order", "group", "unknown"] {
            assert_eq!(snapshot.format(id, &args), "1,234.5");
        }
        assert_eq!(snapshot.format("literal", &args), "1.2");
        assert_eq!(snapshot.format("bad", &args), "{$missing}");
        assert_eq!(snapshot.format("absent", &args), "absent");
    }
    assert_eq!(c.warnings.load(Ordering::Relaxed), 7);
    next.insert_file(&lang("en"), "main.ftl", text);
    next.format("bad", &args);
    next.format("absent", &args);
    assert_eq!(c.warnings.load(Ordering::Relaxed), 8);
}

#[test]
fn a_reload_resets_the_warnings_of_its_language_only_including_attributes() {
    let (en, de) = (lang("en"), lang("de"));
    let languages = Languages::new(spec("en"))
        .language(spec("de"))
        .file("main.ftl");
    let (de_text, en_text) = ("x = { $missing }", "x = X\n    .title = Title");
    let (mut c, _) = Catalog::from_files(
        languages,
        &de,
        &[(&de, "main.ftl", de_text), (&en, "main.ftl", en_text)],
    )
    .unwrap();
    let format_all = |c: &Catalog| {
        for _ in 0..2 {
            assert_eq!(c.format("x", &Args::new()), "X");
            assert_eq!(c.format("x.title", &Args::new()), "Title");
        }
        c.warnings.load(Ordering::Relaxed)
    };
    assert_eq!(format_all(&c), 2);
    c.insert_file(&en, "main.ftl", en_text);
    assert_eq!(format_all(&c), 2);
    c.insert_file(&de, "main.ftl", de_text);
    assert_eq!(format_all(&c), 4);
}

#[test]
fn terms_and_messages_resolve_only_in_their_own_namespace_across_files() {
    let languages = Languages::new(spec("en")).file("main.ftl").file("ui.ftl");
    let en = lang("en");
    let (c, errors) = Catalog::from_files(
        languages,
        &en,
        &[
            (
                &en,
                "main.ftl",
                "brand = Message\nterm-ref = [{ -brand }]\nmsg-ref = [{ brand }]\nno-term = { -menu }",
            ),
            (&en, "ui.ftl", "-brand = Term\nmenu = Menu\n-only = T\nno-msg = { only }"),
        ],
    )
    .unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    let args = Args::new();
    for (id, value) in [
        ("term-ref", "[Term]"),
        ("msg-ref", "[Message]"),
        ("no-term", "{-menu}"),
        ("no-msg", "{only}"),
        ("-brand", "-brand"),
    ] {
        assert_eq!(c.format(id, &args), value, "{id}");
    }
    assert!(c.has("brand") && c.has("menu"));
    assert!(!c.has("only") && !c.has("-brand"));
}

#[test]
fn a_message_may_share_a_name_with_a_function() {
    let c = catalog("en", "NUMBER = Count\nn = { NUMBER }: { NUMBER($n) }");
    assert_eq!(c.format("n", &Args::new().set("n", 1234)), "Count: 1,234");
}

#[test]
fn function_names_stay_apart_from_messages_and_terms_across_reloads() {
    let mut c = catalog(
        "en",
        "NUMBER = Count\n    .title = Total\n-NUMBER = Term\nFOO = Foo\n\
         n = { NUMBER.title } { -NUMBER } { NUMBER($n) }\nf = { FOO(1) }",
    );
    let args = Args::new().set("n", 1234);
    assert_eq!(c.format("n", &args), "Total Term 1,234");
    assert_eq!(c.format("NUMBER.title", &args), "Total");
    assert!(c.has("NUMBER"));
    // A message is not callable as a function.
    assert_eq!(c.format("f", &args), "{FOO()}");
    // The retained NUMBER message is rebuilt next to the function without a conflict.
    let errors = c.insert_file(
        &lang("en"),
        "main.ftl",
        "n = { NUMBER($n) } { NUMBER }\nb = { }",
    );
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(c.format("n", &args), "1,234 Count");
}
