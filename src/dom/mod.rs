//! The document tree: a [`Dom`] of elements and text, read and changed by
//! [`NodeId`].
//!
//! | File | What it holds |
//! | --- | --- |
//! | `node` | node ids, what a node is, storage and lookup |
//! | `tree` | creating, inserting and removing nodes, relatives, traversal |
//! | `text` | text nodes and text content |
//! | `attributes` | attributes, ids and classes |
//! | `inline_style` | single properties of the `style` attribute |
//! | `state` | the flags that `:hover` and its like match |
//! | `query` | finding elements by id and selector |
//! | `changes` | what changed since the later stages last read the tree |
//! | `error` | why a change is refused |
//! | `syntax` | HTML's rules for white space and names |
//! | `bit_set` | the macro behind sets of flags |
//!
//! The methods of [`Dom`] for form controls are in
//! [`controls`](crate::controls).

mod attributes;
mod bit_set;
mod changes;
mod error;
mod inline_style;
mod node;
mod query;
mod state;
mod syntax;
#[cfg(test)]
mod tests;
mod text;
mod tree;

pub(crate) use bit_set::bit_set;
pub(crate) use changes::Dirt;
pub use error::DomError;
pub(crate) use inline_style::{declaration_segments, require_one_declaration};
pub use node::{NodeId, NodeKind};
pub use state::ElementState;
pub(crate) use syntax::{
    collapse_whitespace, is_html_whitespace, lowercase, valid_attribute_name, valid_tag, words,
};

use crate::{controls::Radios, revision::next_revision};
use changes::Changes;
use node::{Data, Node, Slot};

/// A document tree: the document node, elements and text. Comments and the
/// doctype are not kept.
///
/// Element and attribute names are stored in lowercase. The classes of an
/// element always are the words of its `class` attribute, without repeats.
#[derive(Clone)]
pub struct Dom {
    /// The number of this tree, which is part of its ids. Every
    /// [`Dom::new`] and [`Dom::fork`] takes a new one, and a clone keeps it.
    tree: u64,
    /// The nodes. The document node is in the first slot.
    slots: Vec<Slot>,
    /// The empty slots.
    free: Vec<u32>,
    /// How many nodes there are.
    live: usize,
    changes: Changes,

    // The state that the form controls share, which `controls` keeps.
    pub(crate) radios: Radios,
    /// Whether an `option` was ever created. Without one, changes elsewhere
    /// need not look for one around them.
    pub(crate) has_options: bool,
    /// The slot of the select whose picker is open.
    pub(crate) open_select: Option<u32>,
    /// Counts up whenever input from the input method that is under way must
    /// be ignored: focus moved, or a composition was interrupted.
    pub(crate) ime_generation: u64,
}

impl Default for Dom {
    fn default() -> Self {
        Self::new()
    }
}

impl Dom {
    /// A tree with only the document node.
    pub fn new() -> Self {
        Self {
            tree: next_revision(),
            slots: vec![Slot {
                generation: 0,
                node: Some(Node::new(Data::Document)),
            }],
            free: Vec::new(),
            live: 1,
            changes: Changes::new(),
            radios: Radios::default(),
            has_options: false,
            open_select: None,
            ime_generation: 0,
        }
    }

    /// A copy of this tree that is a tree of its own: no id of one names a
    /// node of the other. [`fork_id`](Self::fork_id) turns an id of this tree
    /// into the copy's.
    #[cfg(any(test, feature = "plugin"))]
    pub(crate) fn fork(&self) -> Dom {
        let mut fork = self.clone();
        fork.tree = next_revision();
        for id in fork.changes.ids_mut() {
            id.tree = fork.tree;
        }
        fork
    }

    /// The id in `fork`, a [`fork`](Self::fork) of this tree, of the node
    /// that `id` names here. `None` if `id` is of another tree.
    #[cfg(any(test, feature = "plugin"))]
    pub(crate) fn fork_id(&self, fork: &Dom, id: NodeId) -> Option<NodeId> {
        self.owns(id).then_some(NodeId {
            tree: fork.tree,
            ..id
        })
    }

    /// The document node, which is never removed.
    pub fn root(&self) -> NodeId {
        NodeId {
            tree: self.tree,
            index: 0,
            generation: 0,
        }
    }

    /// The element child of the document node: `<html>` in a parsed
    /// document.
    pub fn document_element(&self) -> Option<NodeId> {
        self.children(self.root())
            .find(|&child| self.tag(child).is_some())
    }

    /// The first `<body>` child of the
    /// [`document_element`](Self::document_element).
    pub fn body(&self) -> Option<NodeId> {
        self.children(self.document_element()?)
            .find(|&child| self.tag(child) == Some("body"))
    }
}
