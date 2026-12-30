//! What the bindings showed at the last update. Every type here is the
//! changing side of a type in [`definition`](super::definition).

use std::ops::{Add, AddAssign, Sub};

use super::{
    definition::{BlockDef, TargetDef},
    snapshot::Snapshot,
};
use crate::{
    NodeId,
    bind::{EvalErrorKind, expression::ListPath},
};

/// The state of a block: of the document's, or of the one in a copy.
#[derive(Default)]
pub(super) struct BlockState {
    /// The nodes that the indices in the definitions stand for. In a copy,
    /// the nodes of an inner template are the root of the copy, and are
    /// never read.
    pub(super) nodes: Vec<NodeId>,
    pub(super) targets: Vec<TargetState>,
    pub(super) templates: Vec<TemplateState>,
}

impl BlockState {
    /// The state of a block before its first update. `parent` finds the
    /// parent of the node with an index.
    pub(super) fn new(
        def: &BlockDef,
        nodes: Vec<NodeId>,
        parent: impl Fn(&[NodeId], usize) -> Option<NodeId>,
    ) -> BlockState {
        let targets = def
            .targets
            .iter()
            .map(|target| TargetState::new(target, parent(&nodes, target.node)))
            .collect();
        let templates = def.templates.iter().map(|_| TemplateState::default());
        BlockState {
            templates: templates.collect(),
            targets,
            nodes,
        }
    }
}

pub(super) struct TargetState {
    /// The parent that the node started with. Once it has another one, the
    /// game moved or removed it, which ends its bindings.
    pub(super) parent: Option<NodeId>,
    pub(super) bindings: Vec<BindingState>,
    pub(super) ended: bool,
}

impl TargetState {
    fn new(def: &TargetDef, parent: Option<NodeId>) -> TargetState {
        let bindings = def.bindings.iter().map(|_| BindingState::default());
        TargetState {
            parent,
            bindings: bindings.collect(),
            ended: false,
        }
    }
}

/// What a binding shows as text. It is `None` for an attribute that is
/// removed, a class that is off, a declaration that is left out and an
/// element that is hidden. What is on without having a text is empty.
pub(super) type Shown = Option<String>;

#[derive(Default)]
pub(super) struct BindingState {
    /// `None` before the first evaluation.
    pub(super) shown: Option<Shown>,
    /// The kinds of errors reported since the binding last succeeded.
    pub(super) reported: Vec<EvalErrorKind>,
}

#[derive(Default)]
pub(super) struct TemplateState {
    /// Whether it had its first update.
    pub(super) started: bool,
    /// Whether the game removed the parent of the copies, which ends them all.
    pub(super) ended: bool,
    /// How to read the list again without evaluating its expression.
    pub(super) list_path: ListPath,
    /// The kinds of errors of the list reported since it last succeeded.
    pub(super) reported: Vec<EvalErrorKind>,
    /// Whether copies were left out at the last update, because the list was
    /// too long or a copy could not be made. Reported once until all fit.
    pub(super) copies_left_out: bool,
    /// Whether entries were left out at the last update, because of the
    /// limit on those of the whole document. Reported in the same way.
    pub(super) entries_left_out: bool,
    /// Whether that is so for this template or for one in its copies. How
    /// many entries fit depends on the templates before it, so it is then
    /// updated even if nothing that it reads changed.
    pub(super) any_entries_left_out: bool,
    /// One per entry of the list. A `data-if` alone has one.
    pub(super) entries: Vec<EntryState>,
    /// What it and the templates in its copies hold.
    pub(super) held: Held,
}

/// How much of the limits of a document is taken.
#[derive(Clone, Copy, Default)]
pub(super) struct Held {
    /// Loop entries, limited by
    /// [`MAX_LOOP_ENTRIES`](crate::limits::MAX_LOOP_ENTRIES).
    pub(super) entries: usize,
    /// Bytes in copies of loop entries, limited by
    /// [`MAX_SNAPSHOT_BYTES`](crate::limits::MAX_SNAPSHOT_BYTES).
    pub(super) snapshot_bytes: usize,
}

impl Add for Held {
    type Output = Held;

    fn add(self, other: Held) -> Held {
        Held {
            entries: self.entries + other.entries,
            snapshot_bytes: self.snapshot_bytes + other.snapshot_bytes,
        }
    }
}

impl AddAssign for Held {
    fn add_assign(&mut self, other: Held) {
        *self = *self + other;
    }
}

impl Sub for Held {
    type Output = Held;

    fn sub(self, other: Held) -> Held {
        Held {
            entries: self.entries - other.entries,
            snapshot_bytes: self.snapshot_bytes - other.snapshot_bytes,
        }
    }
}

/// The state of an entry of a list, or of a `data-if` alone.
#[derive(Default)]
pub(super) struct EntryState {
    /// The entry as it was at the last update.
    pub(super) snapshot: Snapshot,
    /// Whether `data-if` was truthy. `None` before the first evaluation.
    pub(super) condition: Option<bool>,
    /// The kinds of errors of `data-if` reported since it last succeeded.
    pub(super) reported: Vec<EvalErrorKind>,
    /// `None` while `data-if` is falsy, and if no copy could be made.
    pub(super) copy: Option<CopyState>,
}

/// A copy of the element of a template.
pub(super) struct CopyState {
    pub(super) root: NodeId,
    pub(super) block: BlockState,
}
