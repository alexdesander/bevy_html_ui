//! Language tags, the declarations of a game, and negotiation.

use super::*;

#[test]
fn canonical_languages_and_declared_parents() {
    assert_eq!(Language::parse("zh-hans").unwrap().as_str(), "zh-Hans");
    assert_eq!(
        lang("zh-Hant-TW").parents().collect::<Vec<_>>(),
        [lang("zh-Hant"), lang("zh")]
    );
    for tag in ["", "en-US-u-nu-arab", "zh-x-test", "en-US-t-de", "en_US"] {
        assert!(Language::parse(tag).is_err(), "{tag}");
    }
    let languages = Languages::new(spec("en").fonts("Arial, sans-serif"))
        .language(spec("zh"))
        .language(spec("zh-Hant-TW"))
        .file("ui.ftl")
        .pseudo(true);
    assert_eq!(languages.source().fonts, "Arial, sans-serif");
    assert!(languages.has_pseudo());
    assert_eq!(
        languages.chain(&lang("zh-Hant-TW")),
        [lang("zh-Hant-TW"), lang("zh"), lang("en")]
    );
    assert_eq!(languages.chain(&lang("en")), [lang("en")]);
    assert!(languages.language(spec("ZH")).validate().is_err());
    assert!(Languages::new(spec("en")).validate().is_err());
    for name in ["", ".ftl", "a.txt", "a/b.ftl", "../abc.ftl", "C:\\b.ftl"] {
        assert!(
            Languages::new(spec("en")).file(name).validate().is_err(),
            "{name}"
        );
    }
}

#[test]
fn duplicate_file_declarations_are_configuration_errors() {
    let languages = Languages::new(spec("en"))
        .file("main.ftl")
        .file("ui.ftl")
        .file("main.ftl");
    let error = languages.validate().unwrap_err();
    assert!(error.to_string().contains("main.ftl"));
}

#[test]
fn configuration_errors_and_canonical_tags() {
    for (tag, canonical) in [
        ("iw", "he"),
        ("en-us", "en-US"),
        ("EN", "en"),
        ("sh", "sr-Latn"),
    ] {
        let parsed = Language::parse(tag).unwrap();
        assert_eq!(parsed.as_str(), canonical, "{tag}");
        assert_eq!(parsed.to_string().parse::<Language>().unwrap(), parsed);
    }
    assert!(
        Language::parse("en-US-u-nu-arab")
            .unwrap_err()
            .to_string()
            .contains("en-US-u-nu-arab")
    );
    assert!(std::panic::catch_unwind(|| LanguageSpec::new("en_US", "English")).is_err());
    let languages = Languages::new(spec("en"))
        .language(spec("en-US"))
        .file("ui.ftl");
    assert_eq!(languages.chain(&lang("en-US")), [lang("en-US"), lang("en")]);
    assert!(Catalog::new(Languages::new(spec("en"))).is_err());
    let error = Catalog::from_files(languages.clone(), &lang("de"), &[]).unwrap_err();
    assert_eq!(error.to_string(), "unknown language de");
    let (mut c, _) = Catalog::from_files(languages, &lang("en"), &[]).unwrap();
    for (language, file) in [(lang("de"), "ui.ftl"), (lang("en"), "menu.ftl")] {
        let revision = c.revision();
        assert_eq!(c.insert_file(&language, file, "a = A").len(), 1);
        assert_eq!(c.revision(), revision);
    }
    assert!(!c.has("a"));
}

#[test]
fn a_catalog_refuses_duplicate_file_declarations() {
    let languages = Languages::new(spec("en")).file("ui.ftl").file("ui.ftl");
    assert!(Catalog::new(languages.clone()).is_err());
    assert!(Catalog::from_files(languages, &lang("en"), &[]).is_err());
}

#[test]
fn negotiation_uses_the_first_matching_preference_then_script_and_declaration_order() {
    let languages = Languages::new(spec("de"))
        .language(spec("zh-Hans"))
        .language(spec("en-US"))
        .language(spec("en-AU"))
        .language(spec("ru"))
        .file("main.ftl")
        .pseudo(true);
    assert_eq!(
        negotiate(&[lang("zh-TW"), lang("ru")], &languages),
        lang("zh-Hans")
    );
    assert_eq!(negotiate(&[lang("en-GB")], &languages), lang("en-US"));
    assert_eq!(negotiate(&[lang("en-AU")], &languages), lang("en-AU"));
    let languages = languages.language(spec("zh-Hant"));
    for (tag, expected) in [
        ("zh-CN", "zh-Hans"),
        ("zh-SG", "zh-Hans"),
        ("zh-TW", "zh-Hant"),
        ("zh-HK", "zh-Hant"),
        ("ru-RU", "ru"),
        ("ja", "de"),
    ] {
        assert_eq!(negotiate(&[lang(tag)], &languages), lang(expected), "{tag}");
    }
    assert_eq!(
        negotiate(&[lang("ja"), lang("ru-RU"), lang("de")], &languages),
        lang("ru")
    );
    assert_eq!(negotiate(&[], &languages), lang("de"));
    let languages = Languages::new(spec("ru")).file("main.ftl").pseudo(true);
    assert_eq!(negotiate(&[lang(PSEUDO)], &languages), lang("ru"));
    assert_eq!(
        negotiate(&[lang("en-GB")], &languages.language(spec("en"))),
        lang("en")
    );
}

#[test]
fn negotiation_breaks_language_only_ties_by_declaration_order() {
    let languages = Languages::new(spec("de"))
        .language(spec("zh-Hans-SG"))
        .language(spec("zh-Hans"))
        .file("main.ftl");
    assert_eq!(negotiate(&[lang("zh-TW")], &languages), lang("zh-Hans-SG"));
}
