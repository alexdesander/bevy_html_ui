//! What the check of translation files found.

use std::fmt;

use crate::translation::{Language, ParseError};

/// Problems found in the declared files of a locales directory.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Invalid declarations or missing or unreadable files.
    pub files: Vec<FileProblem>,
    /// Fluent syntax errors.
    pub parse: Vec<ParseError>,
    /// Message values and attributes absent from a translation.
    pub missing: Vec<Entry>,
    /// Message values and attributes absent from the source.
    pub extra: Vec<Entry>,
    /// Variables a translation introduces in a pattern.
    pub unknown_variables: Vec<VariableProblem>,
    /// References with no matching pattern in the same language.
    pub undefined_references: Vec<ReferenceProblem>,
    /// Definitions shadowed by earlier ones.
    pub duplicates: Vec<Entry>,
    /// Patterns taking part in reference cycles.
    pub cycles: Vec<Entry>,
}

/// A problem with the declarations or a file the checker could not read.
#[derive(Debug, PartialEq, Eq)]
pub struct FileProblem {
    /// Language of the file.
    pub language: Language,
    /// Declared file name, empty for an invalid configuration.
    pub file: String,
    /// What went wrong.
    pub message: String,
}

/// A message, term or attribute in a report.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    /// Language being checked.
    pub language: Language,
    /// Declared file name, taken from the source for missing patterns.
    pub file: String,
    /// Message or term ID with an optional attribute, such as `play.tip`.
    pub id: String,
}

/// A variable used directly in a translation but absent from the source pattern.
#[derive(Debug, PartialEq, Eq)]
pub struct VariableProblem {
    /// Language of the file.
    pub language: Language,
    /// Declared file name.
    pub file: String,
    /// Message or attribute ID.
    pub id: String,
    /// Variable name without the leading `$`.
    pub variable: String,
}

/// A reference to an undefined message, term or attribute.
#[derive(Debug, PartialEq, Eq)]
pub struct ReferenceProblem {
    /// Language of the file.
    pub language: Language,
    /// Declared file name.
    pub file: String,
    /// ID of the referring pattern.
    pub id: String,
    /// Referenced ID, including the leading `-` for a term.
    pub reference: String,
}

impl Report {
    /// Whether all problem lists are empty.
    pub fn is_clean(&self) -> bool {
        self == &Self::default()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for problem in &self.files {
            let FileProblem {
                language,
                file,
                message,
            } = problem;
            writeln!(f, "locales/{language}/{file}: {message}")?;
        }
        for error in &self.parse {
            writeln!(f, "{error}")?;
        }
        for (problem, entries) in [
            ("missing", &self.missing),
            ("extra", &self.extra),
            ("duplicate", &self.duplicates),
            ("reference cycle", &self.cycles),
        ] {
            for Entry { language, file, id } in entries {
                writeln!(f, "locales/{language}/{file}: {problem} {id}")?;
            }
        }
        for problem in &self.unknown_variables {
            let VariableProblem {
                language,
                file,
                id,
                variable,
            } = problem;
            writeln!(
                f,
                "locales/{language}/{file}: {id}: unknown variable ${variable}"
            )?;
        }
        for problem in &self.undefined_references {
            let ReferenceProblem {
                language,
                file,
                id,
                reference,
            } = problem;
            writeln!(
                f,
                "locales/{language}/{file}: {id}: undefined reference {reference}"
            )?;
        }
        Ok(())
    }
}
