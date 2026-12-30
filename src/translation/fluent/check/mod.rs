//! A check of a game's translation files, for the tests of the game.
//!
//! It compares every translation with the source language, and looks for
//! broken references and duplicates in each language alone. Fallback to
//! another language does not count: a reference has to work in its own.

mod pattern;
mod references;
mod report;

pub use report::{Entry, FileProblem, ReferenceProblem, Report, VariableProblem};

use std::{
    collections::{BTreeMap, HashSet, btree_map},
    fs,
    path::Path,
};

use fluent_syntax::ast;

use super::{Language, Languages, catalog};
use pattern::PatternInfo;
use references::check_references;

/// The patterns of a language by ID. The ID of a term starts with `-`, and
/// that of an attribute is `message.attribute`.
type Patterns<'a> = BTreeMap<String, PatternInfo<'a>>;

/// Checks the declared files under `root/<language>/` against the source language.
/// Checks references within each language, including terms, without applying fallback.
pub fn check(root: &Path, languages: &Languages) -> Report {
    let mut report = Report::default();
    if let Err(error) = languages.validate() {
        report.files.push(FileProblem {
            language: languages.source().id.clone(),
            file: String::new(),
            message: error.to_string(),
        });
        return report;
    }
    let files = languages.files();
    let source = read_language(root, &languages.source().id, files, &mut report);
    for spec in languages.others() {
        let translated = read_language(root, &spec.id, files, &mut report);
        compare(&spec.id, &source, &translated, &mut report);
    }
    report
}

/// Reports where the translation into `language` differs from the source. A
/// language can have terms of its own, so they are not compared.
fn compare(language: &Language, source: &Patterns, translated: &Patterns, report: &mut Report) {
    let is_term = |id: &str| id.starts_with('-');
    for (id, original) in source {
        if !is_term(id) && !translated.contains_key(id) {
            report.missing.push(entry(language, original.file, id));
        }
    }
    for (id, info) in translated {
        if is_term(id) {
            continue;
        }
        let Some(original) = source.get(id) else {
            report.extra.push(entry(language, info.file, id));
            continue;
        };
        for variable in info.variables.difference(&original.variables) {
            report.unknown_variables.push(VariableProblem {
                language: language.clone(),
                file: info.file.into(),
                id: id.clone(),
                variable: variable.clone(),
            });
        }
    }
}

/// Reads the `files` of `language` and reports what is wrong with them alone.
fn read_language<'a>(
    root: &Path,
    language: &Language,
    files: &'a [String],
    report: &mut Report,
) -> Patterns<'a> {
    let directory = root.join(language.as_str());
    let mut patterns = Patterns::new();
    let mut defined = HashSet::new();
    for file in files {
        let text = match fs::read_to_string(directory.join(file)) {
            Ok(text) => text,
            Err(error) => {
                report.files.push(FileProblem {
                    language: language.clone(),
                    file: file.clone(),
                    message: error.to_string(),
                });
                continue;
            }
        };
        let (resource, errors) = catalog::parse(language, file, text);
        report.parse.extend(errors);
        for definition in resource.entries().filter_map(Definition::of) {
            let id = definition.id;
            // A message with attributes alone claims its ID too.
            if !defined.insert(id.clone()) {
                report.duplicates.push(entry(language, file, &id));
                continue;
            }
            for (id, pattern) in definition.patterns {
                match patterns.entry(id) {
                    btree_map::Entry::Vacant(vacant) => {
                        vacant.insert(PatternInfo::of(pattern, file));
                    }
                    btree_map::Entry::Occupied(occupied) => {
                        report
                            .duplicates
                            .push(entry(language, file, occupied.key()));
                    }
                }
            }
        }
    }
    check_references(language, &patterns, report);
    patterns
}

/// A message or a term.
struct Definition<'r> {
    id: String,
    /// The value, if it has one, then the attributes. Each has its own ID.
    patterns: Vec<(String, &'r ast::Pattern<&'r str>)>,
}

impl<'r> Definition<'r> {
    /// `None` for a comment and for what does not parse.
    fn of(entry: &'r ast::Entry<&'r str>) -> Option<Definition<'r>> {
        let (id, value, attributes) = match entry {
            ast::Entry::Message(message) => (
                message.id.name.to_owned(),
                message.value.as_ref(),
                &message.attributes,
            ),
            ast::Entry::Term(term) => (
                format!("-{}", term.id.name),
                Some(&term.value),
                &term.attributes,
            ),
            _ => return None,
        };
        let value = value.map(|pattern| (id.clone(), pattern));
        let attributes = attributes
            .iter()
            .map(|attribute| (format!("{id}.{}", attribute.id.name), &attribute.value));
        let patterns = value.into_iter().chain(attributes).collect();
        Some(Definition { id, patterns })
    }
}

fn entry(language: &Language, file: &str, id: &str) -> Entry {
    Entry {
        language: language.clone(),
        file: file.into(),
        id: id.into(),
    }
}
