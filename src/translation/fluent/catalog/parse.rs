//! Parsing of Fluent files, with errors that tell where they are.

use std::fmt;

use crate::fluent_bundle::FluentResource;

use crate::translation::Language;

/// A syntax error or conflicting definition in a Fluent file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseError {
    /// Language of the file.
    pub language: Language,
    /// Declared file name.
    pub file: String,
    /// One-based line number.
    pub line: u32,
    /// One-based character position within the line.
    pub column: u32,
    /// What went wrong.
    pub message: String,
}

impl ParseError {
    /// The error at the byte `offset` of `text`.
    pub(super) fn new(
        language: &Language,
        file: &str,
        text: &str,
        offset: usize,
        message: String,
    ) -> Self {
        let before = &text[..text.floor_char_boundary(offset)];
        Self {
            language: language.clone(),
            file: file.into(),
            line: before.bytes().filter(|&b| b == b'\n').count() as u32 + 1,
            column: before.rsplit('\n').next().unwrap().chars().count() as u32 + 1,
            message,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "locales/{}/{}:{}:{}: {}",
            self.language, self.file, self.line, self.column, self.message
        )
    }
}

impl std::error::Error for ParseError {}

/// Parses a Fluent file. What does not parse is reported and left out.
pub(in crate::translation) fn parse(
    language: &Language,
    file: &str,
    text: String,
) -> (FluentResource, Vec<ParseError>) {
    let (resource, errors) = match FluentResource::try_new(text) {
        Ok(resource) => return (resource, Vec::new()),
        Err(partial) => partial,
    };
    let errors = errors
        .into_iter()
        .map(|error| {
            ParseError::new(
                language,
                file,
                resource.source(),
                error.pos.start,
                error.to_string(),
            )
        })
        .collect();
    (resource, errors)
}
