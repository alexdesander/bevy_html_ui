//! What a catalog holds of a Fluent file: its entries, and those that a
//! broken newer version of the file lost.

use std::{collections::HashSet, sync::Arc};

use crate::fluent_bundle::FluentResource;
use fluent_syntax::ast::Entry;

/// The ID of a message or a term in `text`, and the byte offset of its name.
/// The ID of a term starts with a `-`, which its name does not include.
pub(super) fn definition<'a>(text: &'a str, entry: &Entry<&'a str>) -> Option<(&'a str, usize)> {
    let (name, prefix) = match entry {
        Entry::Message(message) => (message.id.name, 0),
        Entry::Term(term) => (term.id.name, 1),
        _ => return None,
    };
    // The name is a slice of the text.
    let start = name.as_ptr().addr() - text.as_ptr().addr();
    Some((&text[start - prefix..start + name.len()], start))
}

/// The IDs of the messages and terms in `resource`.
pub(super) fn ids(resource: &FluentResource) -> impl Iterator<Item = &str> {
    resource
        .entries()
        .filter_map(|entry| definition(resource.source(), entry).map(|(id, _)| id))
}

/// The versions of a file that entries are taken from.
#[derive(Clone)]
pub(super) struct FileVersions {
    pub(super) current: Arc<FluentResource>,
    /// Earlier versions with entries that no later one has, newest first.
    pub(super) retained: Vec<Arc<FluentResource>>,
}

impl FileVersions {
    pub(super) fn new(current: FluentResource) -> FileVersions {
        FileVersions {
            current: Arc::new(current),
            retained: Vec::new(),
        }
    }

    fn all(&self) -> impl Iterator<Item = &Arc<FluentResource>> {
        std::iter::once(&self.current).chain(&self.retained)
    }

    /// The IDs in all versions.
    pub(super) fn ids(&self) -> impl Iterator<Item = &str> {
        self.all().flat_map(|resource| ids(resource))
    }

    /// Keeps the versions in `previous` that have entries which this file
    /// lacks.
    pub(super) fn keep_missing(&mut self, previous: &FileVersions) {
        let mut defined: HashSet<_> = ids(&self.current).collect();
        for resource in previous.all() {
            let count = defined.len();
            defined.extend(ids(resource));
            if defined.len() > count {
                self.retained.push(resource.clone());
            }
        }
    }
}
