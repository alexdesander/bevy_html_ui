//! A language tag, and a language that a game offers.

use std::{fmt, str::FromStr};

use icu_locale::{LanguageIdentifier, Locale, LocaleCanonicalizer};
use smol_str::SmolStr;

/// A canonical language tag without extensions.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, bevy_reflect::Reflect)]
#[reflect(opaque)]
pub struct Language(SmolStr);

impl Language {
    /// Parses a language identifier such as `zh-Hans`. Locale extensions are invalid.
    pub fn parse(tag: &str) -> Result<Self, LanguageError> {
        let id = tag
            .parse::<LanguageIdentifier>()
            .map_err(|_| LanguageError(tag.into()))?;
        let mut locale = Locale::from(id);
        LocaleCanonicalizer::new_extended().canonicalize(&mut locale);
        let tag = locale.id.to_string();
        Ok(Self(tag.into()))
    }

    /// The canonical tag.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Successively shorter tags, starting with the closest parent: `zh-Hant`
    /// and `zh` for `zh-Hant-TW`.
    pub fn parents(&self) -> impl Iterator<Item = Language> {
        self.0
            .rmatch_indices('-')
            .map(|(i, _)| Language(self.0[..i].into()))
    }
}

impl FromStr for Language {
    type Err = LanguageError;

    fn from_str(tag: &str) -> Result<Self, Self::Err> {
        Self::parse(tag)
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A tag that is not a language tag, or that has extensions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LanguageError(String);

impl fmt::Display for LanguageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "expected a language tag without extensions, got {:?}",
            self.0
        )
    }
}

impl std::error::Error for LanguageError {}

/// One language offered by a game.
#[derive(Clone, Debug)]
pub struct LanguageSpec {
    /// Canonical language tag.
    pub id: Language,
    /// Name to show in a language picker.
    pub name: String,
    /// CSS font family list, empty by default.
    pub fonts: SmolStr,
}

impl LanguageSpec {
    /// Declares a language. Panics on an invalid tag.
    pub fn new(id: &str, name: impl Into<String>) -> Self {
        Self {
            id: Language::parse(id).unwrap_or_else(|error| panic!("{error}")),
            name: name.into(),
            fonts: SmolStr::default(),
        }
    }

    /// Sets the CSS font family list.
    pub fn fonts(mut self, families: &str) -> Self {
        self.fonts = families.into();
        self
    }
}
