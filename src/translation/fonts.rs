//! Which fonts a language uses.

use std::collections::HashMap;

use smol_str::SmolStr;

#[cfg(feature = "fluent")]
use super::Languages;
use super::{Language, LanguageSpec};
use crate::revision::next_revision;

/// The default shaping language and the fallback families for each language.
#[derive(Clone, Default, Debug)]
pub struct LanguageFonts {
    active: Option<Language>,
    families: HashMap<Language, SmolStr>,
    /// The pseudo-language, if one is offered, and the source language, whose
    /// fonts it has.
    pseudo: Option<(Language, Language)>,
    generation: u64,
}

impl LanguageFonts {
    /// The family lists of `languages`, without an active language.
    pub fn new<'a>(languages: impl IntoIterator<Item = &'a LanguageSpec>) -> Self {
        Self {
            families: languages
                .into_iter()
                .filter(|spec| !spec.fonts.is_empty())
                .map(|spec| (spec.id.clone(), spec.fonts.clone()))
                .collect(),
            pseudo: None,
            generation: next_revision(),
            active: None,
        }
    }

    /// The family lists that a game's declaration has, without an active
    /// language.
    #[cfg(feature = "fluent")]
    pub fn from_languages(languages: &Languages) -> Self {
        Self {
            pseudo: languages
                .pseudo_id()
                .map(|id| (id.clone(), languages.source().id.clone())),
            ..Self::new(languages.declared())
        }
    }

    /// Sets the default shaping language. The pseudo-language uses the source.
    pub fn set_active(&mut self, language: Option<Language>) {
        let language = language.map(|id| self.locale(&id).clone());
        if self.active != language {
            self.active = language;
            self.generation = next_revision();
        }
    }

    /// The shaping language for text without an override.
    pub fn active(&self) -> Option<&Language> {
        self.active.as_ref()
    }

    /// The CSS family list of this language or else of its nearest parent
    /// that declares one (`ja` for `ja-JP`), empty if none does.
    pub fn families(&self, language: &Language) -> &str {
        let language = self.locale(language);
        self.families
            .get(language)
            .or_else(|| language.parents().find_map(|id| self.families.get(&id)))
            .map_or("", SmolStr::as_str)
    }

    /// Identifies this configuration across changes and independent copies.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The language that `language` is shaped as: the source language for the
    /// pseudo-language, and else itself.
    pub(crate) fn locale<'a>(&'a self, language: &'a Language) -> &'a Language {
        match &self.pseudo {
            Some((pseudo, source)) if pseudo == language => source,
            _ => language,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "fluent")]
    #[test]
    fn language_changes_distinguish_even_copies_of_the_same_family_lists() {
        let languages =
            Languages::new(LanguageSpec::new("ja", "日本語").fonts("Mincho, Gothic")).pseudo(true);
        let mut fonts = LanguageFonts::from_languages(&languages);
        let mut other = fonts.clone();
        let initial = fonts.generation();
        let en = Language::parse("en").unwrap();
        let pseudo = Language::parse(crate::translation::PSEUDO).unwrap();
        assert_eq!(fonts.families(&en), "");
        assert_eq!(fonts.families(&pseudo), "Mincho, Gothic");
        assert_eq!(fonts.families(&"ja-JP".parse().unwrap()), "Mincho, Gothic");
        fonts.set_active(Some(pseudo));
        other.set_active(Some(en));
        assert_eq!(fonts.active(), Some(&languages.source().id));
        assert_ne!(fonts.generation(), initial);
        assert_ne!(other.generation(), fonts.generation());
        let current = fonts.generation();
        fonts.set_active(fonts.active().cloned());
        assert_eq!(fonts.generation(), current);
        fonts.set_active(None);
        assert_eq!(fonts.active(), None);
        assert_ne!(fonts.generation(), current);
    }

    #[test]
    fn a_tag_takes_the_families_of_its_nearest_parent_that_declares_some() {
        let fonts = LanguageFonts::new(&[
            LanguageSpec::new("en", "English"),
            LanguageSpec::new("zh", "中文").fonts("Han"),
            LanguageSpec::new("zh-Hans", "简体中文").fonts("Simplified"),
            LanguageSpec::new("zh-Hant", "繁體中文"),
        ]);
        for (tag, families) in [
            ("zh-Hans-CN", "Simplified"),
            ("zh-Hans", "Simplified"),
            ("zh-Hant", "Han"),
            ("zh-Hant-TW", "Han"),
            ("zh-CN", "Han"),
            ("en-US", ""),
            ("zhx", ""),
        ] {
            assert_eq!(fonts.families(&tag.parse().unwrap()), families, "{tag}");
        }
    }
}
