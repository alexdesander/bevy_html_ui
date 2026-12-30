//! Applies the bindings to the tree.
//!
//! An update walks the states of the blocks in document order, together with
//! their definitions. It evaluates what reads a source or a loop entry that
//! changed, and writes to the tree only what then shows as something else.
//!
//! | File | What it updates |
//! | --- | --- |
//! | `target` | the bindings of a node |
//! | `template` | the entries of a `data-for` or `data-if` |
//! | `copies` | making the copies of a template, and where they go |
//! | `radios` | which radio of a group is checked, after everything else |

mod copies;
mod radios;
mod target;
mod template;

use super::{
    Sources,
    definition::{BlockDef, DOCUMENT, Reads},
    scope::{BindingScope, LoopFrame},
    source_table::SourceTable,
    state::{BlockState, Held},
};
use crate::{
    Dom, Location,
    bind::{EvalError, EvalErrorKind, Formatters},
    diagnostic::Diagnostics,
    translation::Translator,
};

/// What one update of the bindings works with.
pub(super) struct Update<'u, 's> {
    pub(super) dom: &'u mut Dom,
    pub(super) blocks: &'u [BlockDef],
    pub(super) source_table: &'u mut SourceTable,
    pub(super) translator: Option<&'u dyn Translator>,
    pub(super) sources: &'s dyn Sources,
    pub(super) formatters: &'u Formatters,
    pub(super) diagnostics: &'u mut Diagnostics,
    /// Counts the expressions evaluated.
    pub(super) evaluated: &'u mut u64,
    pub(super) progress: Progress<'u, 's>,
}

/// How far an update is.
#[derive(Default)]
pub(super) struct Progress<'u, 's> {
    /// The loops around the current block, outermost first.
    frames: Vec<LoopFrame<'u, 's>>,
    /// What the templates up to here hold. The limits are those of the
    /// document, so templates get their share in document order.
    held: Held,
    /// Whether entries were left out in this update. It is reported once.
    entries_left_out: bool,
    /// Whether a copy could not be made in this update. It is reported once.
    copy_failed: bool,
}

impl Update<'_, '_> {
    /// Updates everything, given the state of the document's block.
    pub(super) fn run(mut self, document: &mut BlockState) {
        self.block(DOCUMENT, document);
        radios::show_again(self.dom, self.blocks, DOCUMENT, document);
    }

    /// Updates the bindings and templates of a block, whose definition is
    /// `block`.
    fn block(&mut self, block: usize, state: &mut BlockState) {
        let def = &self.blocks[block];
        for (target, target_state) in def.targets.iter().zip(&mut state.targets) {
            self.target(block, target, state.nodes[target.node], target_state);
        }
        for index in 0..def.templates.len() {
            // Taken out, as a template also looks at the ones after it.
            let mut template = std::mem::take(&mut state.templates[index]);
            self.template(block, index, state, &mut template);
            state.templates[index] = template;
        }
    }
}

impl<'u, 's> Update<'u, 's> {
    /// The scope at the current place.
    fn scope(&self) -> BindingScope<'_, 'u, 's> {
        BindingScope {
            sources: self.sources,
            frames: &self.progress.frames,
        }
    }

    /// Whether anything that `reads` names changed.
    fn is_stale(&self, reads: &Reads) -> bool {
        self.source_table.any_changed(&reads.sources)
            || reads.loops.iter().any(|&level| {
                let frame = self.progress.frames.get(level);
                frame.is_some_and(|frame| frame.changed)
            })
    }
}

/// Reports `error` at `at` unless one of its kind is in `reported`, which
/// has those since the last success.
pub(super) fn report_once(
    diagnostics: &mut Diagnostics,
    reported: &mut Vec<EvalErrorKind>,
    at: Location,
    error: &EvalError,
) {
    if !reported.contains(&error.kind) {
        reported.push(error.kind);
        diagnostics.push(at, &error.message);
    }
}
