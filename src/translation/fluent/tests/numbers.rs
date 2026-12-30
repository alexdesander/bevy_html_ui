//! Numbers in messages, plural forms and `NUMBER`.

use super::*;

#[test]
fn plural_categories_and_number_separators_follow_the_bundle() {
    let ru = catalog(
        "ru",
        "apples = { $n ->\n    [one] { $n } яблоко\n    [few] { $n } яблока\n    [many] { $n } яблок\n   *[other] { $n } яблока\n}",
    );
    for (n, expected) in [
        (1., "1 яблоко"),
        (2., "2 яблока"),
        (5., "5 яблок"),
        (21., "21 яблоко"),
        (1.5, "1,5 яблока"),
    ] {
        assert_eq!(ru.format("apples", &Args::new().set("n", n)), expected);
    }
    let text = "value = { $n }\ncategory = { $n ->\n    [one] one\n    [few] few\n    [many] many\n   *[other] other\n}";
    for (tag, grouped) in [("en", "1,234.5"), ("ru", "1\u{a0}234,5"), ("de", "1.234,5")] {
        assert_eq!(
            catalog(tag, text).format("value", &Args::new().set("n", 1234.5)),
            grouped
        );
    }
    for (tag, n, expected) in [
        ("zh", 1., "other"),
        ("zh", 2., "other"),
        ("ru", 1.5, "other"),
        ("en", 1., "one"),
        ("en", 2., "other"),
        ("en", 1.0004, "one"),
    ] {
        assert_eq!(
            catalog(tag, text).format("category", &Args::new().set("n", n)),
            expected
        );
    }
}

#[test]
fn number_options_and_selection_use_the_same_displayed_digits() {
    let c = catalog(
        "en",
        r#"
plain = { $n }
padded = { NUMBER($n, minimumIntegerDigits: 5, minimumFractionDigits: 2, useGrouping: "false") }
ungrouped = { NUMBER($n, useGrouping: false) }
rounded = { NUMBER($n, maximumFractionDigits: 0) }
precise = { NUMBER($n, maximumFractionDigits: 5) }
plural = { NUMBER($n, maximumFractionDigits: 0) ->
    [one] one
   *[other] other
}
exact = { NUMBER($n, maximumFractionDigits: 0) ->
    [1] exact
   *[other] other
}
long = { NUMBER($n, minimumFractionDigits: 20) ->
    [one] one
   *[other] { NUMBER($n, minimumFractionDigits: 20) }
}
"#,
    );
    for (id, value, expected) in [
        ("padded", 1234.5, "01234.50"),
        ("ungrouped", 1234., "1234"),
        ("rounded", 2.5, "2"),
        ("rounded", 3.5, "4"),
        ("plain", 1.2345, "1.234"),
        ("precise", 1.00043, "1.00043"),
        ("plural", 1.4, "one"),
        ("exact", 1.4, "exact"),
        ("long", 1., "1.00000000000000000000"),
        ("long", 1.9, "1.90000000000000000000"),
        ("plain", f64::NAN, "NaN"),
        ("plain", f64::INFINITY, "∞"),
        ("rounded", f64::NEG_INFINITY, "-∞"),
    ] {
        assert_eq!(
            c.format(id, &Args::new().set("n", value)),
            expected,
            "{id} {value}"
        );
    }
}

#[test]
fn padded_digits_select_plurals_and_options_do_not_affect_exact_keys() {
    let c = catalog(
        "en",
        r#"
plain = { $n }
category = { $n ->
    [one] one
   *[other] other
}
padded = { NUMBER($n, minimumFractionDigits: 1) ->
    [one] one
   *[other] other
}
exact = { NUMBER($n, minimumFractionDigits: 2) ->
    [1] exact
   *[other] { NUMBER($n, minimumFractionDigits: 2) }
}
wide = { NUMBER($n, minimumFractionDigits: 5) }
literal = { NUMBER(1.50) }
"#,
    );
    for (id, value, expected) in [
        ("plain", 1234., "1,234"),
        ("plain", -1234.5, "-1,234.5"),
        ("plain", 1e20, "100,000,000,000,000,000,000"),
        ("category", -1., "one"),
        ("padded", 1., "other"),
        ("exact", 1., "exact"),
        ("exact", 2., "2.00"),
        ("wide", 1.234567, "1.23457"),
        ("literal", 0., "1.50"),
    ] {
        assert_eq!(
            c.format(id, &Args::new().set("n", value)),
            expected,
            "{id} {value}"
        );
    }
    let ru = catalog(
        "ru",
        "category = { $n ->\n    [one] one\n    [few] few\n    [many] many\n   *[other] other\n}",
    );
    assert_eq!(ru.format("category", &Args::new().set("n", 1e20)), "many");
}

#[test]
fn a_number_call_without_a_number_falls_back_and_warns() {
    let languages = Languages::new(spec("en"))
        .language(spec("de"))
        .file("ui.ftl");
    let (c, _) = Catalog::from_files(
        languages,
        &lang("de"),
        &[
            (
                &lang("de"),
                "ui.ftl",
                "n = { NUMBER($s) }\nm = { NUMBER($s) }\ng = { NUMBER($n, useGrouping: true) }",
            ),
            (&lang("en"), "ui.ftl", "n = Plain\nm = { NUMBER($s) } en"),
        ],
    )
    .unwrap();
    let args = Args::new().set("s", "5").set("n", 1234);
    assert_eq!(c.format("n", &args), "Plain");
    assert_eq!(c.format("m", &args), "NUMBER()");
    assert_eq!(c.format("g", &args), "1.234");
    assert_eq!(c.warnings.load(Ordering::Relaxed), 3);
}
