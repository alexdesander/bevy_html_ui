//! The declaration of a game's languages and Fluent files.

use std::{collections::HashSet, fmt};

use unic_langid::LanguageIdentifier;

use super::{Language, LanguageSpec, PSEUDO};

/// The languages and Fluent file names shared by a catalog.
#[derive(Clone, Debug)]
pub struct Languages {
    source: LanguageSpec,
    others: Vec<LanguageSpec>,
    files: Vec<String>,
    /// The pseudo-language, if the game asked for it.
    pseudo: Option<LanguageSpec>,
}

impl Languages {
    /// Starts a declaration with the game's source language.
    pub fn new(source: LanguageSpec) -> Self {
        Self {
            source,
            others: Vec::new(),
            files: Vec::new(),
            pseudo: None,
        }
    }

    /// Adds another language.
    pub fn language(mut self, spec: LanguageSpec) -> Self {
        self.others.push(spec);
        self
    }

    /// Adds a plain file name such as `menu.ftl`, common to all languages.
    pub fn file(mut self, name: &str) -> Self {
        self.files.push(name.into());
        self
    }

    /// Offers a pseudo-language generated from the source.
    pub fn pseudo(mut self, on: bool) -> Self {
        self.pseudo = on.then(|| LanguageSpec::new(PSEUDO, "Pseudo").fonts(&self.source.fonts));
        self
    }

    /// The source language, used as the final fallback.
    pub fn source(&self) -> &LanguageSpec {
        &self.source
    }

    /// Further languages in declaration order.
    pub fn others(&self) -> &[LanguageSpec] {
        &self.others
    }

    /// File names in precedence order.
    pub fn files(&self) -> &[String] {
        &self.files
    }

    /// Whether the pseudo-language was requested.
    pub fn has_pseudo(&self) -> bool {
        self.pseudo.is_some()
    }

    /// Whether this is the enabled pseudo-language.
    pub fn is_pseudo(&self, id: &Language) -> bool {
        self.pseudo_id() == Some(id)
    }

    pub(in crate::translation) fn pseudo_id(&self) -> Option<&Language> {
        self.pseudo.as_ref().map(|spec| &spec.id)
    }

    /// All declarations, source first and the optional pseudo-language last.
    pub fn all(&self) -> impl Iterator<Item = &LanguageSpec> {
        self.declared().chain(&self.pseudo)
    }

    /// All declarations without the pseudo-language, source first.
    pub(in crate::translation) fn declared(&self) -> impl Iterator<Item = &LanguageSpec> {
        std::iter::once(self.source()).chain(self.others())
    }

    /// Looks up a declaration, or the enabled pseudo-language, by canonical tag.
    pub fn get(&self, id: &Language) -> Option<&LanguageSpec> {
        self.all().find(|spec| &spec.id == id)
    }

    /// The active language, its declared parents and the source, each once.
    pub fn chain(&self, active: &Language) -> Vec<Language> {
        if self.is_pseudo(active) {
            return vec![active.clone(), self.source.id.clone()];
        }
        let mut chain = vec![active.clone()];
        chain.extend(
            active
                .parents()
                .filter(|id| !self.is_pseudo(id) && self.get(id).is_some()),
        );
        if !chain.contains(&self.source.id) {
            chain.push(self.source.id.clone());
        }
        chain
    }

    /// Requires unique canonical tags and unique, plain `.ftl` file names.
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.validate_languages()?;
        self.validate_files()
    }

    fn validate_languages(&self) -> Result<(), ConfigError> {
        let mut ids = HashSet::new();
        for spec in self.declared() {
            if spec.id.as_str() == PSEUDO {
                return Err(ConfigError(format!("reserved language {PSEUDO}")));
            }
            // Fluent parses tags with a crate of its own.
            if spec.id.as_str().parse::<LanguageIdentifier>().is_err() {
                return Err(ConfigError(format!("unsupported language {}", spec.id)));
            }
            if !ids.insert(&spec.id) {
                return Err(ConfigError(format!("duplicate language {}", spec.id)));
            }
        }
        Ok(())
    }

    fn validate_files(&self) -> Result<(), ConfigError> {
        if self.files.is_empty() {
            return Err(ConfigError("expected at least one .ftl file".into()));
        }
        let mut names = HashSet::new();
        for name in &self.files {
            let stem = name.strip_suffix(".ftl").unwrap_or("");
            if stem.is_empty() || name.contains(['/', '\\', ':', '\0']) {
                return Err(ConfigError(format!(
                    "invalid translation file name {name:?}"
                )));
            }
            if !names.insert(name) {
                return Err(ConfigError(format!("duplicate translation file {name:?}")));
            }
        }
        Ok(())
    }
}

/// Invalid catalog declarations or initial language.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigError(pub(super) String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// A language absent from the game's declarations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnknownLanguage(pub(super) Language);

impl fmt::Display for UnknownLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown language {}", self.0)
    }
}

impl std::error::Error for UnknownLanguage {}
