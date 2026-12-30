//! The check of translation files.

use super::*;

fn check_tree(files: &[(&str, &str)], problems: usize) -> Report {
    use std::{fs, sync::atomic::AtomicUsize};

    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "bevy-html-ui-locales-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&root).unwrap();
    for (name, text) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let languages = Languages::new(spec("en"))
        .language(spec("de"))
        .file("main.ftl")
        .pseudo(true);
    let languages = if files.iter().any(|(file, _)| file.ends_with("ui.ftl")) {
        languages.file("ui.ftl")
    } else {
        languages
    };
    let report = check(&root, &languages);
    fs::remove_dir_all(root).unwrap();
    assert_eq!(report.is_clean(), problems == 0, "{report}");
    assert_eq!(report.to_string().lines().count(), problems, "{report}");
    report
}

#[test]
fn checker_resolves_across_files_and_keeps_terms_local_to_each_language() {
    check_tree(
        &[
            (
                "en/main.ftl",
                "title = { -title } { item.tip }\nitem = { $name }\n    .tip = Hint",
            ),
            ("en/ui.ftl", "-title = Game"),
            (
                "de/main.ftl",
                "-game = Spiel\nitem = { $name }\n    .tip = Hilfe",
            ),
            ("de/ui.ftl", "title = { -game } { item.tip }"),
        ],
        0,
    );
}

#[test]
fn checker_validates_file_names_before_reading() {
    let languages = Languages::new(spec("en")).file("../menu.ftl");
    let report = check(&std::env::temp_dir(), &languages);
    assert_eq!(
        report.files[0].message,
        languages.validate().unwrap_err().to_string()
    );
}

#[test]
fn checker_reports_missing_directories_and_files_and_locates_parse_errors() {
    for (file, missing) in [("de/main.ftl", "en"), ("en/main.ftl", "de")] {
        let report = check_tree(&[(file, "")], 1);
        assert_eq!(report.files[0].language, lang(missing));
        assert_eq!(report.files[0].file, "main.ftl");
        assert!(!report.files[0].message.is_empty());
    }
    let report = check_tree(
        &[("en/main.ftl", "# Note\na = яя { @ }"), ("de/main.ftl", "")],
        1,
    );
    let error = &report.parse[0];
    assert_eq!(error.language, lang("en"));
    assert_eq!((error.line, error.column), (2, 10));
    assert!(report.to_string().starts_with("locales/en/main.ftl:2:10:"));
}

#[test]
fn checker_compares_messages_and_attributes_against_the_source() {
    let full = "a = A\n    .tip = Hint\nb = B";
    let short = "a = A";
    for (source, translation, missing) in [(full, short, true), (short, full, false)] {
        let report = check_tree(&[("en/main.ftl", source), ("de/main.ftl", translation)], 2);
        let entries = if missing {
            report.missing
        } else {
            report.extra
        };
        assert_eq!(
            entries,
            ["a.tip", "b"].map(|id| Entry {
                language: lang("de"),
                file: "main.ftl".into(),
                id: id.into()
            })
        );
    }
}

#[test]
fn checker_compares_only_direct_variables_in_each_pattern() {
    let report = check_tree(
        &[
            ("en/main.ftl", "a = { b }\n    .tip = { $n }\nb = { $name }"),
            (
                "de/main.ftl",
                "a = { $n ->\n    [one] { b }\n   *[other] { $name }\n}\n    .tip = { NUMBER($cost) }\nb = { $name }",
            ),
        ],
        3,
    );
    let unknown: Vec<_> = report
        .unknown_variables
        .iter()
        .map(|p| (p.id.as_str(), p.variable.as_str()))
        .collect();
    assert_eq!(unknown, [("a", "n"), ("a", "name"), ("a.tip", "cost")]);
}

#[test]
fn checker_reports_undefined_message_term_and_attribute_references() {
    let report = check_tree(
        &[
            ("en/main.ftl", "a = { missing } { -brand } { a.tip }"),
            ("de/main.ftl", "a = A\n-brand = B"),
        ],
        3,
    );
    let references: Vec<_> = report
        .undefined_references
        .iter()
        .map(|p| (p.id.as_str(), p.reference.as_str()))
        .collect();
    assert_eq!(
        references,
        [("a", "-brand"), ("a", "a.tip"), ("a", "missing")]
    );
}

#[test]
fn checker_reports_the_duplicate_in_the_later_file() {
    let report = check_tree(
        &[
            ("en/main.ftl", "a = A"),
            ("en/ui.ftl", "a = B"),
            ("de/main.ftl", "a = A"),
            ("de/ui.ftl", ""),
        ],
        1,
    );
    assert_eq!(
        report.duplicates,
        [Entry {
            language: lang("en"),
            file: "ui.ftl".into(),
            id: "a".into()
        }]
    );
}

#[test]
fn checker_reports_only_cycle_members_including_self_references() {
    let report = check_tree(
        &[
            ("en/main.ftl", "a = { b.tip }\nb = B\n    .tip = { -term }"),
            ("en/ui.ftl", "-term = { b.tip }\nc = { c }"),
            ("de/main.ftl", "a = A\nb = B\n    .tip = Help\nc = C"),
            ("de/ui.ftl", ""),
        ],
        3,
    );
    let mut ids: Vec<_> = report.cycles.iter().map(|p| p.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["-term", "b.tip", "c"]);
}

#[test]
fn checker_reports_duplicates_within_a_file_and_attribute_only_messages() {
    let report = check_tree(
        &[
            (
                "en/main.ftl",
                "a = A\n    .tip = T\n    .tip = U\nb = B\nb = C\nc =\n    .tip = T",
            ),
            ("en/ui.ftl", "c = C\n-t = T\n-t = U"),
            (
                "de/main.ftl",
                "a = A\n    .tip = T\nb = B\nc =\n    .tip = T",
            ),
            ("de/ui.ftl", ""),
        ],
        4,
    );
    let ids: Vec<_> = report
        .duplicates
        .iter()
        .map(|p| (p.file.as_str(), p.id.as_str()))
        .collect();
    assert_eq!(
        ids,
        [
            ("main.ftl", "a.tip"),
            ("main.ftl", "b"),
            ("ui.ftl", "c"),
            ("ui.ftl", "-t")
        ]
    );
}

#[test]
fn checker_reports_unreadable_files_and_problems_in_translations() {
    let report = check_tree(
        &[
            ("en/main.ftl", "a = A\nb = B"),
            ("en/ui.ftl", ""),
            ("de/main.ftl", "a = { b }\nb = { a } { -x }"),
            ("de/ui.ftl/inner", ""),
        ],
        4,
    );
    assert_eq!(
        (
            report.files[0].language.as_str(),
            report.files[0].file.as_str()
        ),
        ("de", "ui.ftl")
    );
    assert_eq!(report.undefined_references[0].language, lang("de"));
    assert_eq!(report.undefined_references[0].reference, "-x");
    assert!(report.cycles.iter().all(|p| p.language == lang("de")));
    assert_eq!(report.cycles.len(), 2);
}

#[test]
fn checker_handles_long_reference_chains() {
    let mut text = String::from("m0 = end\n");
    for i in 1..100_000 {
        text.push_str(&format!("m{i} = {{ m{} }}\n", i - 1));
    }
    text.push_str("m0x = { m99999 }\n");
    check_tree(&[("en/main.ftl", &text), ("de/main.ftl", &text)], 0);
}
