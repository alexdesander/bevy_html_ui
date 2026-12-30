//! The loaded messages of all languages, and formatting by ID.

mod parse;
mod versions;

pub use parse::ParseError;
pub(super) use parse::parse;

use std::{
    collections::{HashMap, HashSet},
    fmt,
    sync::{Arc, Mutex},
};

use fluent_syntax::ast::Pattern;

use super::{ArgValue, Args, ConfigError, Language, Languages, UnknownLanguage, number, pseudo};
use crate::{
    fluent_bundle::{FluentArgs, FluentBundle, FluentError, FluentResource, FluentValue},
    revision::next_revision,
    translation::{TranslateError, Translator},
};
use versions::{FileVersions, definition};

type Bundle = FluentBundle<Arc<FluentResource>>;

/// A snapshot of the loaded messages and the active fallback chain.
/// Clones share unchanged bundles and the record of warnings already emitted.
#[derive(Clone)]
pub struct Catalog {
    languages: Arc<Languages>,
    /// The active language, then those that a missing message is taken from.
    chain: Vec<Language>,
    /// The messages of each language, and of the pseudo-language.
    loaded: HashMap<Language, Arc<LanguageMessages>>,
    /// The IDs that were warned about, by language.
    warned: Arc<Mutex<HashMap<Language, HashSet<String>>>>,
    /// How many warnings were emitted.
    #[cfg(test)]
    pub(super) warnings: Arc<std::sync::atomic::AtomicUsize>,
    revision: u64,
    ready: bool,
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalog")
            .field("languages", &self.languages)
            .field("chain", &self.chain)
            .field("revision", &self.revision)
            .field("ready", &self.ready)
            .finish_non_exhaustive()
    }
}

impl Catalog {
    /// Starts an empty, unready catalog in the source language.
    pub fn new(languages: Languages) -> Result<Self, ConfigError> {
        languages.validate()?;
        Ok(Self {
            chain: languages.chain(&languages.source().id),
            languages: Arc::new(languages),
            loaded: HashMap::new(),
            warned: Arc::default(),
            #[cfg(test)]
            warnings: Arc::default(),
            revision: next_revision(),
            ready: false,
        })
    }

    /// Builds a ready catalog from (language, file name, Fluent source) triples.
    /// Valid entries are available even if there are diagnostics.
    pub fn from_files(
        languages: Languages,
        active: &Language,
        files: &[(&Language, &str, &str)],
    ) -> Result<(Self, Vec<ParseError>), ConfigError> {
        let mut catalog = Self::new(languages)?;
        catalog
            .set_active(active)
            .map_err(|error| ConfigError(error.to_string()))?;
        let mut errors = Vec::new();
        for &(language, file, text) in files {
            errors.extend(catalog.insert_file(language, file, text));
        }
        catalog.mark_ready();
        Ok((catalog, errors))
    }

    /// Adds or replaces a file. On a partial parse, absent entries keep their
    /// previous values until the next successful parse of this file.
    pub fn insert_file(&mut self, language: &Language, file: &str, text: &str) -> Vec<ParseError> {
        if self.languages.is_pseudo(language)
            || self.languages.get(language).is_none()
            || !self.languages.files().iter().any(|name| name == file)
        {
            return vec![ParseError::new(
                language,
                file,
                text,
                0,
                "undeclared language or file".into(),
            )];
        }
        let (resource, mut errors) = parse(language, file, text.into());
        let mut new = FileVersions::new(resource);
        if !errors.is_empty()
            && let Some(previous) = self
                .loaded
                .get(language)
                .and_then(|loaded| loaded.files.get(file))
        {
            new.keep_missing(previous);
        }
        self.replace(language, file, Some(new), &mut errors);
        errors
    }

    /// Drops the file, including its retained entries, after a load failure.
    pub fn remove_file(&mut self, language: &Language, file: &str) {
        if self
            .loaded
            .get(language)
            .is_some_and(|loaded| loaded.files.contains_key(file))
        {
            self.replace(language, file, None, &mut Vec::new());
        }
    }

    /// Replaces or, for `None`, removes a file, and builds the messages of its
    /// language again. Conflicts of its entries are added to `errors`.
    fn replace(
        &mut self,
        language: &Language,
        file: &str,
        new: Option<FileVersions>,
        errors: &mut Vec<ParseError>,
    ) {
        let mut files = self
            .loaded
            .get(language)
            .map(|loaded| loaded.files.clone())
            .unwrap_or_default();
        let old = files.remove(file);
        if let Some(new) = new {
            files.insert(file.into(), new);
        }
        let changed: HashSet<&str> = old
            .iter()
            .chain(files.get(file))
            .flat_map(FileVersions::ids)
            .collect();
        let pseudo = self
            .languages
            .pseudo_id()
            .filter(|_| language == &self.languages.source().id);
        for language in std::iter::once(language).chain(pseudo) {
            self.forget_warnings(language, &changed);
        }

        let names = self.languages.files();
        let bundle = build_bundle(language, names, &files, |error, id| {
            if changed.contains(id) {
                self.warn(language, id, &error);
                errors.push(error);
            }
        });
        if let Some(pseudo) = pseudo {
            // It has the messages of the source, whose conflicts are reported
            // above.
            let mut bundle = build_bundle(language, names, &files, |_, _| {});
            bundle.set_transform(Some(pseudo::transform));
            let messages = LanguageMessages {
                files: HashMap::new(),
                bundle,
            };
            self.loaded.insert(pseudo.clone(), Arc::new(messages));
        }
        let messages = LanguageMessages { files, bundle };
        self.loaded.insert(language.clone(), Arc::new(messages));
        self.revision = next_revision();
    }

    /// Selects a declared language or the enabled pseudo-language, and its fallback chain.
    pub fn set_active(&mut self, language: &Language) -> Result<(), UnknownLanguage> {
        if self.languages.get(language).is_none() {
            return Err(UnknownLanguage(language.clone()));
        }
        self.chain = self.languages.chain(language);
        self.revision = next_revision();
        Ok(())
    }

    /// The selected language.
    pub fn active(&self) -> &Language {
        &self.chain[0]
    }

    /// The declarations used to build this catalog.
    pub fn languages(&self) -> &Languages {
        &self.languages
    }

    /// A process-wide revision for this snapshot.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether formatting and lookup are enabled.
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// Enables formatting after the initial load.
    pub fn mark_ready(&mut self) {
        if !self.ready {
            self.ready = true;
            self.revision = next_revision();
        }
    }

    /// The messages of `language`, and the pattern of the message or attribute
    /// `id` among them.
    fn find(&self, language: &Language, id: &str) -> Option<(&LanguageMessages, &Pattern<&str>)> {
        let messages = self.loaded.get(language)?;
        Some((messages, messages.pattern(id)?))
    }

    /// Whether any language in the active chain defines the message or attribute.
    pub fn has(&self, id: &str) -> bool {
        self.ready
            && self
                .chain
                .iter()
                .any(|language| self.find(language, id).is_some())
    }

    /// Formats `id` or `id.attribute` in the first language that resolves it
    /// cleanly. Returns the first erroneous rendering if all fail, the ID if
    /// none defines it, or an empty string while loading.
    pub fn format(&self, id: &str, args: &Args) -> String {
        let mut out = String::new();
        self.format_into(id, args, &mut out);
        out
    }

    /// Appends the formatted message to an existing buffer.
    pub fn format_into(&self, id: &str, args: &Args, out: &mut String) {
        if !self.ready {
            return;
        }
        let args = to_fluent(args);
        let start = out.len();
        let mut first_faulty = None;
        for language in &self.chain {
            let Some((messages, pattern)) = self.find(language, id) else {
                self.warn(language, id, "missing translation");
                continue;
            };
            let mut errors = Vec::new();
            let is_pseudo = self.languages.is_pseudo(language);
            if is_pseudo {
                out.push('[');
            }
            messages
                .bundle
                .write_pattern(out, pattern, Some(&args), &mut errors)
                .unwrap();
            if is_pseudo {
                out.push(']');
            }
            if self.is_faultless(language, id, &errors) {
                return;
            }
            first_faulty.get_or_insert_with(|| out[start..].to_owned());
            out.truncate(start);
        }
        out.push_str(first_faulty.as_deref().unwrap_or(id));
    }

    /// Warns about what went wrong when the message `id` was formatted just
    /// before, and returns whether its text can be used.
    fn is_faultless(&self, language: &Language, id: &str, errors: &[FluentError]) -> bool {
        // Always taken, so that it is not there for the next message.
        let problem = number::take_problem();
        if let Some(error) = errors.first() {
            self.warn(language, id, error);
            return false;
        }
        match problem {
            Some(number::Problem::Operand) => {
                self.warn(language, id, "NUMBER requires one numeric argument");
                false
            }
            Some(number::Problem::Option(name)) => {
                self.warn(language, id, format_args!("ignored NUMBER option {name}"));
                true
            }
            None => true,
        }
    }

    /// Logs a problem of the message `id`, but only the first one until the
    /// message is loaded again.
    fn warn(&self, language: &Language, id: &str, problem: impl fmt::Display) {
        {
            let mut warned = self.warned.lock().unwrap();
            // Looked up first, so that a repeat allocates nothing. Bindings
            // can format a message every frame.
            if warned.get(language).is_some_and(|ids| ids.contains(id)) {
                return;
            }
            warned
                .entry(language.clone())
                .or_default()
                .insert(id.into());
        }
        #[cfg(test)]
        self.warnings
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        tracing::warn!(%language, id, "{problem}");
    }

    /// Warns again about the messages `changed` and their attributes.
    fn forget_warnings(&self, language: &Language, changed: &HashSet<&str>) {
        if let Some(ids) = self.warned.lock().unwrap().get_mut(language) {
            ids.retain(|id| !changed.contains(id.split('.').next().unwrap()));
        }
    }
}

impl Translator for Catalog {
    fn revision(&self) -> u64 {
        self.revision
    }

    /// Never fails: what [`Catalog::format`] falls back to is shown too.
    fn translate(&self, id: &str, args: &Args) -> Result<String, TranslateError> {
        Ok(self.format(id, args))
    }
}

/// The arguments as Fluent takes them.
fn to_fluent(args: &Args) -> FluentArgs<'_> {
    let mut fluent = FluentArgs::with_capacity(args.iter().count());
    for (name, value) in args.iter() {
        let value = match value {
            ArgValue::String(s) => FluentValue::from(s.as_str()),
            ArgValue::Bool(b) => (if *b { "true" } else { "false" }).into(),
            ArgValue::Int(i) => i.into(),
            ArgValue::Float(n) => n.into(),
        };
        fluent.set(name, value);
    }
    fluent
}

/// The messages of a language.
struct LanguageMessages {
    /// The files by name. Empty for the pseudo-language.
    files: HashMap<String, FileVersions>,
    bundle: Bundle,
}

impl LanguageMessages {
    /// The pattern of the message `id`, or of `id.attribute`.
    fn pattern(&self, id: &str) -> Option<&Pattern<&str>> {
        if let Some((id, attribute)) = id.split_once('.') {
            let message = self.bundle.get_message(id)?;
            Some(message.get_attribute(attribute)?.value())
        } else {
            self.bundle.get_message(id)?.value()
        }
    }
}

/// Builds the bundle of `language` from `files`, in the order of `names`.
///
/// The first definition of an ID wins. `conflict` gets an error for each
/// later one in the current files, with its ID.
fn build_bundle(
    language: &Language,
    names: &[String],
    files: &HashMap<String, FileVersions>,
    mut conflict: impl FnMut(ParseError, &str),
) -> Bundle {
    let locale = language.as_str().parse().expect("validated language");
    let mut bundle = Bundle::new(locale);
    bundle.set_use_isolating(false);
    bundle.set_formatter(Some(number::format));
    bundle.add_function("NUMBER", number::number).unwrap();
    let files = names
        .iter()
        .filter_map(|name| Some((name, files.get(name)?)));
    for (name, file) in files.clone() {
        let text = file.current.source();
        bundle.add_resource_with_conflicts(file.current.clone(), |entry, error| {
            let (id, offset) = definition(text, entry).unwrap();
            let error = ParseError::new(language, name, text, offset, error.to_string());
            conflict(error, id);
        });
    }
    // Retained entries come after the current ones of every file, as they
    // only fill gaps.
    for (_, file) in files {
        for resource in &file.retained {
            let _ = bundle.add_resource(resource.clone());
        }
    }
    bundle
}
