//! What changed in a tree since the style and layout stages last read it, so
//! that they redo only what a change calls for.
//!
//! There are three records, and [`Dom::clear_dirt`] resets them together:
//!
//! - the [`Dirt`] of each node, with a mark on its ancestors that leads to it;
//! - the lists of the nodes that were removed or moved;
//! - the list of the attributes that were set or removed.
//!
//! The lists have a bounded length. One that would grow past its bound is
//! given up, and its readers then assume that anything may have changed.

use smol_str::SmolStr;

use super::{Dom, ElementState, NodeId, bit_set, node::Data};
use crate::limits::MAX_NODES;

/// How many attribute changes a [`Dom`] lists by name between two calls of
/// [`Dom::clear_dirt`].
const MAX_CHANGED_ATTRIBUTES: usize = 1024;

bit_set! {
    /// What changed about a node since [`Dom::clear_dirt`].
    pub(crate) Dirt {
        /// The text of a text node.
        TEXT = 0;
        /// An element's attributes.
        ATTRIBUTE = 1;
        /// An element's classes. [`ATTRIBUTE`](Self::ATTRIBUTE) is set too,
        /// because the `class` attribute changed.
        CLASS = 2;
        /// An element's [`ElementState`].
        STATE = 3;
        /// The node's list of children: one was inserted, moved away or
        /// removed.
        CHILDREN = 4;
        /// Some node below this one has dirt.
        DESCENDANT = 5;
        /// An element's `style` attribute. [`ATTRIBUTE`](Self::ATTRIBUTE) is
        /// set too.
        STYLE = 6;
        /// What a form control shows: its value, its checkedness, its
        /// selected option or the labels of its options.
        CONTROL = 7;
    }
}

/// The changes of a tree since [`Dom::clear_dirt`], apart from the [`Dirt`]
/// that each node keeps itself.
#[derive(Clone)]
pub(super) struct Changes {
    /// Whether anything changed.
    any: bool,
    /// `None` once one of the lists would have held more than [`MAX_NODES`].
    nodes: Option<NodeLists>,
    /// The attributes set or removed, with their elements. `None` once there
    /// were more than [`MAX_CHANGED_ATTRIBUTES`].
    attributes: Option<Vec<(NodeId, SmolStr)>>,
    /// How many times a node moved since the tree was made. This one is
    /// never reset.
    moves: u64,
}

/// The nodes that were freed, and those that moved to another place.
#[derive(Clone, Default)]
struct NodeLists {
    removed: Vec<NodeId>,
    moved: Vec<NodeId>,
}

impl Changes {
    pub(super) fn new() -> Self {
        Self {
            any: false,
            nodes: Some(NodeLists::default()),
            attributes: Some(Vec::new()),
            moves: 0,
        }
    }

    pub(super) fn record_removal(&mut self, node: NodeId) {
        self.any = true;
        self.list(node, |nodes| &mut nodes.removed);
    }

    pub(super) fn record_move(&mut self, node: NodeId) {
        self.moves += 1;
        self.list(node, |nodes| &mut nodes.moved);
    }

    /// Adds `node` to the list that `of` picks, or gives up both lists if it
    /// is full.
    fn list(&mut self, node: NodeId, of: fn(&mut NodeLists) -> &mut Vec<NodeId>) {
        let Some(nodes) = &mut self.nodes else {
            return;
        };
        let list = of(nodes);
        if list.len() < MAX_NODES {
            list.push(node);
        } else {
            self.nodes = None;
        }
    }

    fn record_attribute(&mut self, node: NodeId, name: SmolStr) {
        if let Some(attributes) = &mut self.attributes {
            if attributes.len() < MAX_CHANGED_ATTRIBUTES {
                attributes.push((node, name));
            } else {
                self.attributes = None;
            }
        }
    }

    fn clear(&mut self) {
        self.any = false;
        let nodes = self.nodes.get_or_insert_default();
        nodes.removed.clear();
        nodes.moved.clear();
        self.attributes = Some(Vec::new());
    }

    /// Every id in the lists, to change it.
    #[cfg(any(test, feature = "plugin"))]
    pub(super) fn ids_mut(&mut self) -> impl Iterator<Item = &mut NodeId> {
        let nodes = self
            .nodes
            .iter_mut()
            .flat_map(|nodes| nodes.removed.iter_mut().chain(&mut nodes.moved));
        let attributes = self.attributes.iter_mut().flatten().map(|(id, _)| id);
        nodes.chain(attributes)
    }
}

/// Reading and resetting the changes.
impl Dom {
    /// What changed about `node` since [`clear_dirt`](Self::clear_dirt).
    pub(crate) fn dirt(&self, node: NodeId) -> Dirt {
        self.node(node).map_or(Dirt::empty(), |node| node.dirt)
    }

    /// The state flags of an element that were set or cleared since
    /// [`clear_dirt`](Self::clear_dirt).
    pub(crate) fn changed_state(&self, node: NodeId) -> ElementState {
        self.element(node)
            .map_or(ElementState::empty(), |element| element.changed_state)
    }

    /// Whether anything changed since [`clear_dirt`](Self::clear_dirt).
    pub(crate) fn is_dirty(&self) -> bool {
        self.changes.any
    }

    /// The nodes freed since [`clear_dirt`](Self::clear_dirt). Empty if there
    /// were too many to list, which [`unlisted`](Self::unlisted) tells.
    pub(crate) fn removed(&self) -> &[NodeId] {
        self.changes
            .nodes
            .as_ref()
            .map_or(&[], |nodes| &nodes.removed)
    }

    /// The nodes that were taken from a parent and inserted again since
    /// [`clear_dirt`](Self::clear_dirt). Empty if there were too many to
    /// list, which [`unlisted`](Self::unlisted) tells.
    ///
    /// Such a node may have left the document without being freed, if its new
    /// parent is not in it.
    pub(crate) fn moved(&self) -> &[NodeId] {
        self.changes
            .nodes
            .as_ref()
            .map_or(&[], |nodes| &nodes.moved)
    }

    /// How many times a node [`moved`](Self::moved) since the tree was made.
    /// It counts on while the moves are [`unlisted`](Self::unlisted).
    pub(crate) fn moves(&self) -> u64 {
        self.changes.moves
    }

    /// Whether more than [`MAX_NODES`] nodes were freed, or as many moved,
    /// since [`clear_dirt`](Self::clear_dirt). Any node may then have been
    /// freed or moved.
    pub(crate) fn unlisted(&self) -> bool {
        self.changes.nodes.is_none()
    }

    /// The attributes set or removed since [`clear_dirt`](Self::clear_dirt),
    /// with their elements and their names in lowercase. `None` if there were
    /// too many to list, so that any attribute may have changed.
    pub(crate) fn changed_attributes(&self) -> Option<&[(NodeId, SmolStr)]> {
        self.changes.attributes.as_deref()
    }

    /// Forgets every change recorded so far.
    pub(crate) fn clear_dirt(&mut self) {
        for node in self.slots.iter_mut().filter_map(|slot| slot.node.as_mut()) {
            node.dirt = Dirt::empty();
            if let Data::Element(element) = &mut node.data {
                element.changed_state = ElementState::empty();
            }
        }
        self.changes.clear();
    }
}

/// Recording changes.
impl Dom {
    /// Adds dirt to a node, and [`Dirt::DESCENDANT`] to its ancestors.
    pub(super) fn mark(&mut self, index: u32, dirt: Dirt) {
        self.changes.any = true;
        let node = self.linked_mut(index);
        node.dirt |= dirt;
        let mut parent = node.parent;
        while let Some(index) = parent {
            let node = self.linked_mut(index);
            // The ancestors of a node with DESCENDANT all have it already.
            if node.dirt.contains(Dirt::DESCENDANT) {
                break;
            }
            node.dirt |= Dirt::DESCENDANT;
            parent = node.parent;
        }
    }

    /// Marks an element whose attribute `name` was set or removed, and lists
    /// the change.
    pub(super) fn mark_attribute(&mut self, node: NodeId, name: SmolStr) {
        let dirt = match name.as_str() {
            "class" => Dirt::ATTRIBUTE | Dirt::CLASS,
            "style" => Dirt::ATTRIBUTE | Dirt::STYLE,
            _ => Dirt::ATTRIBUTE,
        };
        self.mark(node.index, dirt);
        self.changes.record_attribute(node, name);
    }

    /// Marks that what the form control `node` shows changed.
    pub(crate) fn mark_control(&mut self, node: NodeId) {
        if self.contains(node) {
            self.mark(node.index, Dirt::CONTROL);
        }
    }
}
