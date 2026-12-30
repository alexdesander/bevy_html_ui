//! Broken files, duplicates, and the entries that a reload keeps.

use super::*;

#[test]
fn a_term_and_message_can_share_a_name_even_on_partial_reload() {
    let mut c = catalog("en", "-brand = Voyage\nbrand = Play { -brand }");
    assert_eq!(c.format("brand", &Args::new()), "Play Voyage");
    let errors = c.insert_file(
        &lang("en"),
        "main.ftl",
        "brand = Open { -brand }\n-brand = { }",
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(c.format("brand", &Args::new()), "Open Voyage");
}

#[test]
fn a_duplicate_message_is_located_independently_of_a_term() {
    let mut c = catalog("en", "a = A");
    let errors = c.insert_file(&lang("en"), "ui.ftl", "a = B\na = C\n-a = T");
    let positions: Vec<_> = errors.iter().map(|e| (e.line, e.column)).collect();
    assert_eq!(positions, [(1, 1), (2, 1)]);
}

#[test]
fn duplicate_terms_point_at_their_own_identifiers() {
    let mut c = catalog("en", "-a = A");
    let errors = c.insert_file(&lang("en"), "ui.ftl", "-a = B\na = C\n-a = D");
    let positions: Vec<_> = errors.iter().map(|e| (e.line, e.column)).collect();
    assert_eq!(positions, [(1, 2), (3, 2)]);
    assert_eq!(c.format("a", &Args::new()), "C");
}

#[test]
fn a_partial_reload_keeps_whole_entries_until_a_clean_parse() {
    let mut c = catalog(
        "en",
        "-term = old\nbutton = Play\n    .tip = Start\nother = Deleted",
    );
    let en = lang("en");
    let errors = c.insert_file(
        &en,
        "main.ftl",
        "a = { -term }\nxx!\nbutton = New\n    .tip = { }\nb = OK",
    );
    assert_eq!((errors[0].line, errors[0].column), (2, 3));
    assert!(
        errors[0]
            .to_string()
            .starts_with("locales/en/main.ftl:2:3: ")
    );
    let args = Args::new();
    for (id, value) in [
        ("a", "old"),
        ("button", "Play"),
        ("button.tip", "Start"),
        ("other", "Deleted"),
        ("b", "OK"),
    ] {
        assert_eq!(c.format(id, &args), value);
    }
    assert!(
        !c.insert_file(&en, "main.ftl", "bad!\n-term = new\nbutton = Next")
            .is_empty()
    );
    assert_eq!(c.format("a", &args), "new");
    assert_eq!(c.format("button", &args), "Next");
    assert!(!c.has("button.tip"));
    assert!(c.insert_file(&en, "main.ftl", "button = Done").is_empty());
    for id in ["other", "a", "b", "button.tip"] {
        assert!(!c.has(id));
    }
}

#[test]
fn current_entries_win_before_retained_ones_in_file_order() {
    let languages = Languages::new(spec("en"))
        .file("main.ftl")
        .file("ui.ftl")
        .file("other.ftl");
    let mut c = Catalog::new(languages).unwrap();
    c.mark_ready();
    let en = lang("en");
    c.insert_file(&en, "ui.ftl", "b = B\na = Second");
    let errors = c.insert_file(&en, "main.ftl", "a = First");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].file, "ui.ftl");
    assert_eq!(errors[0].line, 2);
    assert!(c.insert_file(&en, "other.ftl", "c = C").is_empty());
    assert_eq!(c.format("a", &Args::new()), "First");
    c.insert_file(&en, "main.ftl", "a = { }");
    assert_eq!(c.format("a", &Args::new()), "Second");
    c.remove_file(&en, "ui.ftl");
    assert_eq!(c.format("a", &Args::new()), "First");
}

#[test]
fn parse_error_columns_count_characters() {
    let errors = catalog("en", "").insert_file(&lang("en"), "main.ftl", "a = яя { @ }\nb = B");
    assert_eq!((errors[0].line, errors[0].column), (1, 10));
}

#[test]
fn each_duplicate_in_one_file_is_reported_at_its_own_line() {
    let errors = catalog("en", "").insert_file(&lang("en"), "main.ftl", "a = 1\na = 2\na = 3");
    assert_eq!(errors.iter().map(|e| e.line).collect::<Vec<_>>(), [2, 3]);
}

#[test]
fn broken_attributes_keep_whole_previous_terms_and_messages() {
    let mut c = catalog(
        "en",
        "-t = T\n    .y = old\nb = { -t }\nm = M\n    .p = P\n    .x = old\nn = N\n\n    .x = old",
    );
    let en = lang("en");
    let errors = c.insert_file(
        &en,
        "main.ftl",
        "-t = T2\n    .y = { }\nb = { -t }!\nm = M2\n    .p = P2\n    .x = { }\nn = N2\n\n    .x = { }",
    );
    assert_eq!(errors.len(), 3);
    let args = Args::new();
    for (id, value) in [
        ("b", "T!"),
        ("m", "M"),
        ("m.p", "P"),
        ("n", "N"),
        ("n.x", "old"),
    ] {
        assert_eq!(c.format(id, &args), value, "{id}");
    }
    c.remove_file(&en, "main.ftl");
    assert!(!c.has("m"));
}

#[test]
fn a_duplicate_term_across_files_keeps_the_first_declared_file() {
    let mut c = catalog("en", "");
    let en = lang("en");
    assert!(
        c.insert_file(&en, "ui.ftl", "t = message\n\n-t = UI")
            .is_empty()
    );
    let errors = c.insert_file(&en, "main.ftl", "-t = Main\nm = { -t }");
    assert_eq!(
        errors.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["locales/en/ui.ftl:3:2: Attempt to override an existing term: \"t\"."]
    );
    assert_eq!(c.format("m", &Args::new()), "Main");
    assert_eq!(c.format("t", &Args::new()), "message");
}

#[test]
fn a_partial_reload_reports_its_duplicates_and_keeps_missing_entries() {
    let mut c = catalog("en", "a = 1\nb = B");
    let errors = c.insert_file(&lang("en"), "main.ftl", "a = 2\na = 3\nb = { }");
    let mut positions: Vec<_> = errors.iter().map(|e| (e.line, e.column)).collect();
    positions.sort();
    assert_eq!(positions, [(2, 1), (3, 7)], "{errors:?}");
    assert_eq!(c.format("a", &Args::new()), "2");
    assert_eq!(c.format("b", &Args::new()), "B");
}
