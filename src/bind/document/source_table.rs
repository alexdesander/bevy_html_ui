//! The sources that the bindings of a document read, and which of them
//! changed.

use super::Sources;
use crate::{Location, diagnostic::Diagnostics, translation::Translator};

/// The index of the translator, which counts as a source of every expression
/// that calls `t()`. It is always in the table.
pub(super) const TRANSLATOR: usize = 0;

/// The sources by index.
pub(super) struct SourceTable(Vec<SourceState>);

struct SourceState {
    /// `None` for the translator.
    name: Option<Box<str>>,
    /// The revision at the last update. `None` before the first one, and
    /// `Some(None)` if the source had no value.
    seen: Option<Option<u64>>,
    /// Whether the revision changed at this update.
    changed: bool,
    /// Whether it was reported that the source has no value, and it got none
    /// since.
    reported_missing: bool,
    /// How many targets and templates of the document's block read it and
    /// have not ended. Without any, the source is not asked any more.
    users: usize,
    /// Where the first binding that reads it is.
    location: Location,
}

impl SourceState {
    fn new(name: Option<Box<str>>, location: Location) -> Self {
        Self {
            name,
            seen: None,
            changed: false,
            reported_missing: false,
            users: 0,
            location,
        }
    }

    /// Asks for the revision and notes whether it changed.
    fn refresh(
        &mut self,
        sources: &dyn Sources,
        translator: Option<&dyn Translator>,
        diagnostics: &mut Diagnostics,
    ) {
        self.changed = false;
        if self.users == 0 {
            return;
        }
        let revision = match &self.name {
            Some(name) => sources.revision(name),
            None => translator.map(|translator| translator.revision()),
        };
        if self.seen == Some(revision) {
            return;
        }
        self.seen = Some(revision);
        self.changed = true;
        let Some(name) = &self.name else { return };
        let missing = revision.is_none();
        if missing && !self.reported_missing {
            let message = format!("the source `{name}` has no value");
            diagnostics.push(self.location, &message);
        }
        self.reported_missing = missing;
    }
}

impl Default for SourceTable {
    /// A table with the translator alone.
    fn default() -> SourceTable {
        SourceTable(vec![SourceState::new(None, Location::START)])
    }
}

impl SourceTable {
    /// Makes the translator count as changed at the next update.
    pub(super) fn forget_translator(&mut self) {
        self.0[TRANSLATOR].seen = None;
    }

    /// How many sources there are, without the translator.
    pub(super) fn named_count(&self) -> usize {
        self.0.len() - 1
    }

    pub(super) fn find(&self, name: &str) -> Option<usize> {
        self.0
            .iter()
            .position(|source| source.name.as_deref() == Some(name))
    }

    /// The index of the source `name`, which is added if it is new. `location`
    /// is where the binding is that reads it.
    pub(super) fn find_or_add(&mut self, name: &str, location: Location) -> usize {
        self.find(name).unwrap_or_else(|| {
            self.0.push(SourceState::new(Some(name.into()), location));
            self.0.len() - 1
        })
    }

    /// Asks every source in use for its revision once, and returns whether
    /// any changed.
    pub(super) fn refresh(
        &mut self,
        sources: &dyn Sources,
        translator: Option<&dyn Translator>,
        diagnostics: &mut Diagnostics,
    ) -> bool {
        let mut any_changed = false;
        for source in &mut self.0 {
            source.refresh(sources, translator, diagnostics);
            any_changed |= source.changed;
        }
        any_changed
    }

    /// Whether any of `sources` changed at this update.
    pub(super) fn any_changed(&self, sources: &[usize]) -> bool {
        sources.iter().any(|&source| self.0[source].changed)
    }

    /// Counts a new user of each of `sources`.
    pub(super) fn add_user(&mut self, sources: &[usize]) {
        for &source in sources {
            self.0[source].users += 1;
        }
    }

    /// Counts one user less of each of `sources`.
    pub(super) fn remove_user(&mut self, sources: &[usize]) {
        for &source in sources {
            self.0[source].users -= 1;
        }
    }
}
