//! The offered language that fits the preferred ones best.

use icu_locale::{LanguageIdentifier, LocaleExpander};

use super::{Language, Languages};

/// The declared language for the first of the `preferred` ones that has a
/// match, or the source language if none has.
///
/// The same tag is the best match, then the same language in the script that
/// both are likely written in, then the same language alone. Among equal
/// matches, the first declared one wins.
pub fn negotiate(preferred: &[Language], languages: &Languages) -> Language {
    let expander = LocaleExpander::new_extended();
    // Adds the likely script and region, as in `zh-Hant-TW` for `zh-TW`.
    let expand = |tag: &Language| {
        let mut id: LanguageIdentifier = tag.as_str().parse().expect("validated language");
        expander.maximize(&mut id);
        id
    };
    for preference in preferred {
        let wanted = expand(preference);
        let mut same_language = None;
        let mut same_script = None;
        for spec in languages.declared() {
            if &spec.id == preference {
                return spec.id.clone();
            }
            let candidate = expand(&spec.id);
            if candidate.language == wanted.language {
                same_language.get_or_insert(&spec.id);
                if candidate.script == wanted.script {
                    same_script.get_or_insert(&spec.id);
                }
            }
        }
        if let Some(id) = same_script.or(same_language) {
            return id.clone();
        }
    }
    languages.source().id.clone()
}
