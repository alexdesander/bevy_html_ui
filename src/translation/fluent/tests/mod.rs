//! Tests of the translations, apart from the plugin.

mod catalog;
mod check;
mod languages;
mod numbers;
mod pseudo;
mod reload;

use std::sync::atomic::Ordering;

use super::*;

fn lang(tag: &str) -> Language {
    tag.parse().unwrap()
}

fn spec(tag: &str) -> LanguageSpec {
    LanguageSpec::new(tag, tag)
}

fn catalog(tag: &str, text: &str) -> Catalog {
    let languages = Languages::new(spec(tag)).file("main.ftl").file("ui.ftl");
    let (catalog, errors) =
        Catalog::from_files(languages, &lang(tag), &[(&lang(tag), "main.ftl", text)]).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    catalog
}
