//! The pseudo-language.

use super::*;

#[test]
fn pseudo_is_reserved_and_uses_the_source_even_with_an_english_parent() {
    let pseudo = lang(PSEUDO);
    assert!(
        Languages::new(spec(PSEUDO))
            .file("main.ftl")
            .validate()
            .is_err()
    );
    let languages = Languages::new(spec("ru").fonts("Inter"))
        .file("main.ftl")
        .pseudo(true)
        .language(spec("en"));
    assert!(
        languages
            .clone()
            .language(spec("en-xa"))
            .validate()
            .is_err()
    );
    let last = languages.all().last().unwrap();
    assert!(languages.is_pseudo(&last.id));
    assert_eq!(last.id, pseudo);
    assert_eq!(last.name, "Pseudo");
    assert_eq!(last.fonts, "Inter");
    assert_eq!(languages.chain(&pseudo), [pseudo.clone(), lang("ru")]);
    let disabled = languages.pseudo(false);
    assert!(disabled.get(&pseudo).is_none());
    assert!(Catalog::new(disabled).unwrap().set_active(&pseudo).is_err());
}

#[test]
fn pseudo_expands_each_text_element_and_brackets_the_final_rendering_once() {
    let languages = Languages::new(spec("ru"))
        .file("main.ftl")
        .file("ui.ftl")
        .pseudo(true);
    let ru = lang("ru");
    let pseudo = lang(PSEUDO);
    let (mut c, errors) = Catalog::from_files(languages, &ru, &[
        (&ru, "main.ftl", "-brand = ABC\nname = { -brand }\n    .tip = Hello\nnumber = { NUMBER($n) }"),
        (&ru, "ui.ftl", "title = Go{ $who }世界{ name }{ name.tip }{ \"OK\" }\ncount = { $n ->\n    [few] { $n } раз\n   *[other] Other\n}\nwidth = abcdefghijklmnopqrst"),
    ]).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    c.set_active(&pseudo).unwrap();
    let mut out = "Label: ".to_string();
    c.format_into("title", &Args::new().set("who", "Sam"), &mut out);
    assert_eq!(out, "Label: [Ğó~Sam世界~ÁɃÇ~~Ĥéľľó~~OK]");
    assert_eq!(c.format("width", &Args::new()).chars().count(), 27 + 2);
    assert_eq!(
        c.format("count", &Args::new().set("n", 1234)),
        "[1\u{a0}234 раз~~]"
    );
    assert_eq!(c.format("number", &Args::new().set("n", 1.5)), "[1,5]");
    assert_eq!(c.format("name.tip", &Args::new()), "[Ĥéľľó~~]");
    assert!(c.insert_file(&ru, "main.ftl", "name = A").is_empty());
    assert_eq!(c.format("name", &Args::new()), "[Á~]");
    assert!(!c.insert_file(&ru, "main.ftl", "name = { }").is_empty());
    assert_eq!(c.format("name", &Args::new()), "[Á~]");
    c.remove_file(&ru, "main.ftl");
    assert!(!c.has("name"));
    assert_eq!(c.format("name", &Args::new()), "name");
}

#[test]
fn pseudo_follows_only_the_source_and_resets_its_warnings_on_source_reloads() {
    let (en, de, pseudo) = (lang("en"), lang("de"), lang(PSEUDO));
    let languages = Languages::new(spec("en"))
        .language(spec("de"))
        .file("main.ftl")
        .pseudo(true);
    let (mut c, errors) = Catalog::from_files(
        languages,
        &pseudo,
        &[
            (&en, "main.ftl", "a = Ab\nbad = { $missing }"),
            (&de, "main.ftl", "a = De"),
        ],
    )
    .unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(!c.insert_file(&pseudo, "main.ftl", "a = Zz").is_empty());
    assert!(
        c.insert_file(&de, "main.ftl", "a = Dd\nbad = Gut")
            .is_empty()
    );
    assert_eq!(c.format("a", &Args::new()), "[Áƀ~]");
    assert!(c.has("bad"));
    assert_eq!(c.format("bad", &Args::new()), "[{$missing}]");
    c.format("bad", &Args::new());
    let warned = c.warnings.load(Ordering::Relaxed);
    c.insert_file(&de, "main.ftl", "a = Dd\nbad = Gut");
    c.format("bad", &Args::new());
    assert_eq!(c.warnings.load(Ordering::Relaxed), warned);
    c.insert_file(&en, "main.ftl", "a = Ab\nbad = { $missing }");
    c.format("bad", &Args::new());
    assert_eq!(c.warnings.load(Ordering::Relaxed), warned + 2);
}
