//! What a node is, and how nodes are stored and found.
//!
//! The nodes of a tree live in one array of slots. A removed node leaves its
//! slot free for a later one. Each slot counts the nodes it held in its
//! generation, which is part of a [`NodeId`], so an old id never finds a
//! later node.
//!
//! Links between nodes are plain slot indexes. They always name live nodes,
//! so following one needs no check.

use smol_str::SmolStr;

use super::{Dirt, Dom, DomError, ElementState};
use crate::{controls::Control, limits::MAX_NODES};

/// Names a node of a [`Dom`].
///
/// An id names one node for good. The id of a removed node never names a
/// node created later, and an id of one tree never names a node of another.
/// Every method of [`Dom`] and [`Document`](crate::Document) accepts such an
/// id and treats it as naming nothing.
///
/// In a clone of a tree, an id names the same node as in the original. A
/// node created in the tree or in its clone after the cloning can share its
/// id with a node created in the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId {
    pub(super) tree: u64,
    pub(super) index: u32,
    pub(super) generation: u32,
}

impl NodeId {
    /// The node's slot, which no other live node shares.
    pub(crate) fn index(self) -> usize {
        self.index as usize
    }

    /// How many nodes the slot held before this one.
    pub(crate) fn generation(self) -> u32 {
        self.generation
    }

    /// The same id with another index.
    pub(crate) fn with_index(self, index: u32) -> NodeId {
        NodeId { index, ..self }
    }
}

/// What a node is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind<'a> {
    /// The document node, [`Dom::root`].
    Document,
    /// An element.
    Element {
        /// The tag name, in lowercase.
        tag: &'a str,
    },
    /// A text node, with its text.
    Text(&'a str),
}

/// A place for a node in the array of a [`Dom`].
#[derive(Clone)]
pub(super) struct Slot {
    pub(super) generation: u32,
    pub(super) node: Option<Node>,
}

/// A node with its links to its relatives, which are slot indexes.
#[derive(Clone)]
pub(super) struct Node {
    pub(super) data: Data,
    pub(super) parent: Option<u32>,
    pub(super) first_child: Option<u32>,
    pub(super) last_child: Option<u32>,
    pub(super) next_sibling: Option<u32>,
    pub(super) previous_sibling: Option<u32>,
    /// What changed since [`Dom::clear_dirt`].
    pub(super) dirt: Dirt,
}

impl Node {
    /// A node without relatives.
    pub(super) fn new(data: Data) -> Self {
        Self {
            data,
            parent: None,
            first_child: None,
            last_child: None,
            next_sibling: None,
            previous_sibling: None,
            dirt: Dirt::empty(),
        }
    }
}

/// The content of a node, by its kind.
#[derive(Clone)]
pub(super) enum Data {
    Document,
    Element(Element),
    Text(String),
}

#[derive(Clone)]
pub(super) struct Element {
    /// In lowercase.
    pub(super) tag: SmolStr,
    /// The names, in lowercase, and values, in the order they were first set.
    pub(super) attributes: Vec<(SmolStr, String)>,
    /// Where the `id` attribute is in `attributes`, so that
    /// [`Dom::id`] needs no search.
    pub(super) id_index: Option<u8>,
    /// The words of the `class` attribute, without repeats.
    pub(super) classes: Vec<SmolStr>,
    pub(super) state: ElementState,
    /// The flags set or cleared since [`Dom::clear_dirt`].
    pub(super) changed_state: ElementState,
    /// What the element keeps as a form control, if it is one.
    pub(super) control: Option<Box<Control>>,
}

impl Dom {
    /// Whether `node` names a node of this document.
    pub fn contains(&self, node: NodeId) -> bool {
        self.node(node).is_some()
    }

    /// What `node` is, or `None` if it does not exist.
    pub fn kind(&self, node: NodeId) -> Option<NodeKind<'_>> {
        Some(match &self.node(node)?.data {
            Data::Document => NodeKind::Document,
            Data::Element(element) => NodeKind::Element { tag: &element.tag },
            Data::Text(text) => NodeKind::Text(text),
        })
    }

    /// The tag name of an element, in lowercase.
    pub fn tag(&self, node: NodeId) -> Option<&str> {
        self.element(node).map(|element| element.tag.as_str())
    }

    /// Whether `node` is an id of this tree, of a live or a removed node.
    pub(crate) fn owns(&self, node: NodeId) -> bool {
        node.tree == self.tree
    }

    /// The live node in the slot `index`.
    pub(crate) fn live_id(&self, index: u32) -> Option<NodeId> {
        let slot = self.slots.get(index as usize)?;
        slot.node.as_ref().map(|_| self.id_of(index))
    }

    /// The form control state of `node`, if it is a control.
    pub(crate) fn control(&self, node: NodeId) -> Option<&Control> {
        self.element(node)?.control.as_deref()
    }

    /// As [`control`](Self::control), to change it.
    pub(crate) fn control_mut(&mut self, node: NodeId) -> Option<&mut Control> {
        self.element_mut(node).ok()?.control.as_deref_mut()
    }

    /// Stores a new node in a free slot, or in a new one.
    pub(super) fn allocate(&mut self, data: Data) -> Result<NodeId, DomError> {
        if self.live >= MAX_NODES {
            return Err(DomError::TooManyNodes);
        }
        self.live += 1;
        let node = Some(Node::new(data));
        let index = match self.free.pop() {
            Some(index) => {
                self.slots[index as usize].node = node;
                index
            }
            None => {
                self.slots.push(Slot {
                    generation: 0,
                    node,
                });
                // MAX_NODES keeps the number of slots far below u32::MAX.
                self.slots.len() as u32 - 1
            }
        };
        Ok(self.id_of(index))
    }

    /// Empties the slot of the live node `node`, which ends its id.
    pub(super) fn free_slot(&mut self, node: NodeId) {
        let slot = &mut self.slots[node.index()];
        slot.node = None;
        slot.generation = slot.generation.wrapping_add(1);
        // A slot at the last generation is never used again: one more node in
        // it would wrap the count and bring old ids back to life.
        if slot.generation != u32::MAX {
            self.free.push(node.index);
        }
        self.live -= 1;
    }

    pub(super) fn node(&self, id: NodeId) -> Option<&Node> {
        if !self.owns(id) {
            return None;
        }
        let slot = self.slots.get(id.index())?;
        slot.node
            .as_ref()
            .filter(|_| slot.generation == id.generation)
    }

    pub(super) fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        if !self.owns(id) {
            return None;
        }
        let slot = self.slots.get_mut(id.index())?;
        slot.node
            .as_mut()
            .filter(|_| slot.generation == id.generation)
    }

    pub(super) fn element(&self, id: NodeId) -> Option<&Element> {
        match &self.node(id)?.data {
            Data::Element(element) => Some(element),
            _ => None,
        }
    }

    pub(super) fn element_mut(&mut self, id: NodeId) -> Result<&mut Element, DomError> {
        match &mut self.node_mut(id).ok_or(DomError::NoSuchNode)?.data {
            Data::Element(element) => Ok(element),
            _ => Err(DomError::NotAnElement),
        }
    }

    /// The node that a link names.
    pub(super) fn linked(&self, index: u32) -> &Node {
        self.slots[index as usize]
            .node
            .as_ref()
            .expect("linked nodes are live")
    }

    /// As [`linked`](Self::linked), to change it.
    pub(super) fn linked_mut(&mut self, index: u32) -> &mut Node {
        self.slots[index as usize]
            .node
            .as_mut()
            .expect("linked nodes are live")
    }

    /// The id of the node that a link names.
    pub(super) fn id_of(&self, index: u32) -> NodeId {
        NodeId {
            tree: self.tree,
            index,
            generation: self.slots[index as usize].generation,
        }
    }
}
