//! The messages of one language, which can refer to each other.

use rustc_hash::FxHashMap;
use std::borrow::Borrow;
use std::borrow::Cow;
use std::collections::hash_map::Entry as HashEntry;
use std::default::Default;
use std::fmt;

use fluent_syntax::ast;
use intl_memoizer::concurrent::IntlLangMemoizer;
use unic_langid::LanguageIdentifier;

use crate::fluent_bundle::args::FluentArgs;
use crate::fluent_bundle::entry::{Entry, FluentFunction, GetEntry};
use crate::fluent_bundle::errors::{EntryKind, FluentError};
use crate::fluent_bundle::message::FluentMessage;
use crate::fluent_bundle::resolver::{Scope, WriteValue};
use crate::fluent_bundle::resource::FluentResource;
use crate::fluent_bundle::types::FluentValue;

/// The messages of some Fluent files in one language.
///
/// Add files with [`add_resource`](Self::add_resource), find a message with
/// [`get_message`](Self::get_message), and write its value or an attribute
/// with [`write_pattern`](Self::write_pattern). Problems of a message are
/// collected as [`FluentError`]s, and a text is written anyway.
pub struct FluentBundle<R> {
    pub(crate) resources: Vec<R>,
    pub(crate) entries: FxHashMap<String, Entry>,
    pub(crate) terms: FxHashMap<String, Entry>,
    pub(crate) functions: FxHashMap<String, FluentFunction>,
    pub(crate) intls: IntlLangMemoizer,
    pub(crate) use_isolating: bool,
    pub(crate) transform: Option<fn(&str) -> Cow<str>>,
    pub(crate) formatter: Option<fn(&FluentValue, &IntlLangMemoizer) -> Option<String>>,
}

impl<R> FluentBundle<R> {
    /// Adds the entries of a file. An entry with an ID that is taken already is
    /// ignored and reported.
    pub fn add_resource(&mut self, r: R) -> Result<(), Vec<FluentError>>
    where
        R: Borrow<FluentResource>,
    {
        let mut errors = vec![];
        self.add_resource_with_conflicts(r, |_, error| errors.push(error));
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Like [`Self::add_resource`], but reports each conflict with the rejected source entry.
    pub fn add_resource_with_conflicts(
        &mut self,
        r: R,
        mut on_conflict: impl FnMut(&ast::Entry<&str>, FluentError),
    ) where
        R: Borrow<FluentResource>,
    {
        let res = r.borrow();
        let res_pos = self.resources.len();

        for (entry_pos, source) in res.entries().enumerate() {
            let pos = (res_pos, entry_pos);
            let (entries, id, entry, kind) = match source {
                ast::Entry::Message(m) => (
                    &mut self.entries,
                    m.id.name,
                    Entry::Message(pos),
                    EntryKind::Message,
                ),
                ast::Entry::Term(t) => (
                    &mut self.terms,
                    t.id.name,
                    Entry::Term(pos),
                    EntryKind::Term,
                ),
                _ => continue,
            };

            match entries.entry(id.to_string()) {
                HashEntry::Vacant(empty) => {
                    empty.insert(entry);
                }
                HashEntry::Occupied(_) => {
                    on_conflict(
                        source,
                        FluentError::Overriding {
                            kind,
                            id: id.to_string(),
                        },
                    );
                }
            }
        }
        self.resources.push(r);
    }

    /// When formatting patterns, `FluentBundle` inserts
    /// Unicode Directionality Isolation Marks to indicate
    /// that the direction of a placeable may differ from
    /// the surrounding message.
    ///
    /// This is important for cases such as when a
    /// right-to-left user name is presented in the
    /// left-to-right message.
    ///
    /// In some cases, such as testing, the user may want
    /// to disable the isolating.
    pub fn set_use_isolating(&mut self, value: bool) {
        self.use_isolating = value;
    }

    /// This method allows to specify a function that will
    /// be called on all textual fragments of the pattern
    /// during formatting.
    ///
    /// This is currently primarily used for pseudolocalization,
    /// and `fluent-pseudo` crate provides a function
    /// that can be passed here.
    pub fn set_transform(&mut self, func: Option<fn(&str) -> Cow<str>>) {
        self.transform = func;
    }

    /// This method allows to specify a function that will
    /// be called before any `FluentValue` is formatted
    /// allowing overrides.
    ///
    /// It's particularly useful for plugging in an external
    /// formatter for `FluentValue::Number`.
    pub fn set_formatter(
        &mut self,
        func: Option<fn(&FluentValue, &IntlLangMemoizer) -> Option<String>>,
    ) {
        self.formatter = func;
    }

    /// Retrieves a `FluentMessage` from a bundle.
    pub fn get_message<'l>(&'l self, id: &str) -> Option<FluentMessage<'l>>
    where
        R: Borrow<FluentResource>,
    {
        self.get_entry_message(id).map(Into::into)
    }

    /// Writes a formatted pattern which comes from a `FluentMessage`.
    pub fn write_pattern<'bundle, W>(
        &'bundle self,
        w: &mut W,
        pattern: &'bundle ast::Pattern<&str>,
        args: Option<&'bundle FluentArgs>,
        errors: &mut Vec<FluentError>,
    ) -> fmt::Result
    where
        R: Borrow<FluentResource>,
        W: fmt::Write,
    {
        let mut scope = Scope::new(self, args, Some(errors));
        pattern.write(w, &mut scope)
    }

    /// Makes the provided rust function available to messages with the name `id`. See
    /// the [FTL syntax guide] to learn how these are used in messages.
    ///
    /// FTL functions accept both positional and named args. The rust function you
    /// provide therefore has two parameters: a slice of values for the positional
    /// args, and a `FluentArgs` for named args.
    ///
    /// [FTL syntax guide]: https://projectfluent.org/fluent/guide/functions.html
    pub fn add_function<F>(&mut self, id: &str, func: F) -> Result<(), FluentError>
    where
        F: for<'a> Fn(&[FluentValue<'a>], &FluentArgs) -> FluentValue<'a> + Sync + Send + 'static,
    {
        match self.functions.entry(id.to_owned()) {
            HashEntry::Vacant(entry) => {
                entry.insert(Box::new(func));
                Ok(())
            }
            HashEntry::Occupied(_) => Err(FluentError::Overriding {
                kind: EntryKind::Function,
                id: id.to_owned(),
            }),
        }
    }
}

impl<R> FluentBundle<R> {
    /// An empty bundle for `locale`.
    pub fn new(locale: LanguageIdentifier) -> Self {
        Self {
            resources: vec![],
            entries: FxHashMap::default(),
            terms: FxHashMap::default(),
            functions: FxHashMap::default(),
            intls: IntlLangMemoizer::new(locale),
            use_isolating: true,
            transform: None,
            formatter: None,
        }
    }
}
