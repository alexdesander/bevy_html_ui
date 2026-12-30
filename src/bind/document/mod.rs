//! The bindings of a document: what its markup declares, compiled once, and
//! what of it shows at the moment.
//!
//! # Definitions, states and updates
//!
//! ```html
//! <h1>{{bag.name}}</h1>
//! <ul>
//!   <li data-for="item : bag.items">
//!     {{item.name}} <b data-if="item.rare">rare</b>
//!   </li>
//! </ul>
//! ```
//!
//! An element with `data-for` or `data-if` is a *template*. The compiler
//! takes it out of the tree and keeps a description of its nodes, from which
//! an update makes the copies that show.
//!
//! What is bound as a unit is a *block*: the document without its templates,
//! or a template without the templates in it. The example has three:
//!
//! | Block | Targets | Templates |
//! | --- | --- | --- |
//! | the document | the text in `h1` | `li` |
//! | `li` | the text with `item.name` | `b` |
//! | `b` | none | none |
//!
//! There is one *definition* of each block. The document has one *state*,
//! and every copy of a template has its own, with its nodes and the last
//! values. For a bag with two items, of which the second is rare, the states
//! are:
//!
//! ```text
//! BlockState of the document
//! └ TemplateState of li
//!   ├ EntryState 0 ─ CopyState ─ BlockState of li
//!   │                            └ TemplateState of b
//!   │                              └ EntryState 0, no copy
//!   └ EntryState 1 ─ CopyState ─ BlockState of li
//!                                └ TemplateState of b
//!                                  └ EntryState 0 ─ CopyState ─ BlockState of b
//! ```
//!
//! An *update* first asks the sources for their revisions. If one changed, it
//! walks the states next to their definitions, evaluates what is stale, and
//! makes, removes and changes copies on the way.
//!
//! # Files
//!
//! | File | What it holds |
//! | --- | --- |
//! | `definition` | what the markup declares |
//! | `compile` | from the parsed tree to definitions |
//! | `state` | what shows at the moment |
//! | `update` | from changed sources to the tree |
//! | `source_table` | the sources in use, and which changed |
//! | `scope` | what a name in an expression stands for |
//! | `evaluate` | what a single binding shows |
//! | `attributes` | `class` and `style`, which bindings share |
//! | `snapshot` | copies of loop entries, to tell whether they changed |
//! | `locate` | finding the bindings of an element for an event |
//! | `action` | markup actions |
//! | `write_path` | where a two-way bound control writes to |

mod action;
mod attributes;
mod compile;
mod definition;
mod evaluate;
mod locate;
mod scope;
mod snapshot;
mod source_table;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod write_path;

pub(crate) use action::{ActionEvent, ArgumentReports};

use std::collections::HashSet;
use std::sync::Arc;

use bevy_reflect::PartialReflect;
use smol_str::SmolStr;

use super::{Formatters, write::Writes};
use crate::{
    Diagnostic, Dom, Location, NodeId,
    diagnostic::Diagnostics,
    translation::{Translator, is_same},
};
use definition::{BlockDef, DOCUMENT};
use source_table::SourceTable;
use state::BlockState;
use update::{Progress, Update};

/// The named sources that a document's bindings read, such as `player` in
/// `{{player.health}}`.
pub trait Sources {
    /// A number that is another one whenever the source may have changed. An
    /// update asks for it once for each name that the bindings read, so it
    /// should be cheap.
    ///
    /// `None` means that the source has no value at the moment. It then reads
    /// as null, which is reported at the first binding that reads it. It is
    /// reported again only if the source had a value in between.
    fn revision(&self, name: &str) -> Option<u64>;

    /// The value of the source. `None` if it has none, which reads as null.
    fn value(&self, name: &str) -> Option<&dyn PartialReflect>;
}

/// Where each binding of a parsed document is, as
/// [`Parsed::binding_locations`](crate::html::Parsed::binding_locations)
/// lists them.
type BindingLocations = Vec<(NodeId, Option<SmolStr>, Vec<Location>)>;

/// A document's bindings.
#[derive(Default)]
pub(crate) struct Bindings {
    /// What `t()` asks for its texts.
    pub(crate) translator: Option<Arc<dyn Translator>>,
    /// Where the bindings are, until they are compiled.
    locations: Option<BindingLocations>,
    /// The document's block, then each other one after the block it is in.
    /// Empty until the bindings are compiled.
    blocks: Vec<BlockDef>,
    /// The state of the document's block.
    document: BlockState,
    source_table: SourceTable,
    /// The events that markup actions are declared for.
    events: HashSet<SmolStr>,
    /// Whether any binding is two-way.
    two_way: bool,
    /// Whether the bindings were compiled and never applied. The next update
    /// then runs even if no source changed.
    never_applied: bool,
    /// The writes of two-way bound controls.
    pub(super) writes: Writes,
}

impl Bindings {
    /// The bindings at `locations`, compiled at the first update.
    pub(crate) fn new(
        locations: BindingLocations,
        translator: Option<Arc<dyn Translator>>,
    ) -> Bindings {
        Bindings {
            translator,
            locations: Some(locations),
            ..Bindings::default()
        }
    }

    /// Sets what `t()` asks. Another translator counts as a change, whatever
    /// its revision.
    pub(crate) fn set_translator(&mut self, translator: Option<Arc<dyn Translator>>) {
        if !is_same(self.translator.as_ref(), translator.as_ref()) {
            self.source_table.forget_translator();
        }
        self.translator = translator;
    }

    /// Compiles the bindings from `dom` if that was not done yet, without
    /// applying them.
    pub(crate) fn compile_now(&mut self, dom: &mut Dom) -> Vec<Diagnostic> {
        let mut diagnostics = Diagnostics::default();
        self.compile(dom, &mut diagnostics);
        diagnostics.into_vec()
    }

    /// Compiles the bindings on the first call, then applies the values that
    /// changed to `dom`. Counts each binding, list and condition that it
    /// evaluates in `evaluated`.
    pub(crate) fn update(
        &mut self,
        dom: &mut Dom,
        sources: &dyn Sources,
        formatters: &Formatters,
        evaluated: &mut u64,
    ) -> Vec<Diagnostic> {
        let mut diagnostics = Diagnostics::default();
        self.compile(dom, &mut diagnostics);
        let translator = self.translator.as_deref();
        let any_changed = self
            .source_table
            .refresh(sources, translator, &mut diagnostics);
        let first = std::mem::take(&mut self.never_applied);
        if any_changed || first {
            let update = Update {
                dom,
                blocks: &self.blocks,
                source_table: &mut self.source_table,
                translator,
                sources,
                formatters,
                diagnostics: &mut diagnostics,
                evaluated,
                progress: Progress::default(),
            };
            update.run(&mut self.document);
        }
        diagnostics.into_vec()
    }

    /// Compiles the bindings if that was not done yet, and takes the
    /// templates out of `dom`.
    fn compile(&mut self, dom: &mut Dom, diagnostics: &mut Diagnostics) {
        let Some(locations) = self.locations.take() else {
            return;
        };
        let compiled = compile::compile(dom, &locations, diagnostics);
        for element in compiled.template_elements {
            dom.remove(element);
        }
        self.document = BlockState::new(
            &compiled.blocks[DOCUMENT],
            compiled.document_nodes,
            |nodes, node| dom.parent(nodes[node]),
        );
        self.blocks = compiled.blocks;
        self.source_table = compiled.sources;
        self.events = compiled.events;
        self.two_way = compiled.two_way;
        self.never_applied = true;
    }

    /// The estimated bytes that the snapshots of loop entries hold.
    #[cfg(test)]
    pub(crate) fn snapshot_bytes(&self) -> usize {
        let templates = self.document.templates.iter();
        templates.map(|template| template.held.snapshot_bytes).sum()
    }
}
