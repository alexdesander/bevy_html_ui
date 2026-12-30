//! The shape of the tree: creating, inserting and removing nodes, and
//! walking from one to its relatives.

use std::iter;

use super::{
    Dirt, Dom, DomError, ElementState, NodeId,
    node::{Data, Element, Node},
    syntax::{lowercase, valid_tag},
};
use crate::{controls::ControlKind, limits::MAX_DEPTH};

/// Creating nodes and changing where they are.
impl Dom {
    /// Creates an element that is not yet in the tree. The tag name is
    /// stored in lowercase.
    ///
    /// # Errors
    /// [`DomError::InvalidTag`] or [`DomError::TooManyNodes`].
    pub fn create_element(&mut self, tag: &str) -> Result<NodeId, DomError> {
        if !valid_tag(tag) {
            return Err(DomError::InvalidTag);
        }
        let tag = lowercase(tag);
        let (control, state) = match ControlKind::of(&tag, None) {
            Some(kind) => {
                let (control, state) = Dom::new_control(kind);
                (Some(control), state)
            }
            None => (None, ElementState::empty()),
        };
        let node = self.allocate(Data::Element(Element {
            tag,
            attributes: Vec::new(),
            id_index: None,
            classes: Vec::new(),
            state,
            changed_state: ElementState::empty(),
            control,
        }))?;
        self.has_options |= self.control_kind(node) == Some(ControlKind::Option);
        Ok(node)
    }

    /// Creates a text node that is not yet in the tree.
    ///
    /// # Errors
    /// [`DomError::TooManyNodes`].
    pub fn create_text(&mut self, text: &str) -> Result<NodeId, DomError> {
        self.allocate(Data::Text(text.to_owned()))
    }

    /// Makes `child` the last child of `parent`. A child that already has a
    /// parent moves.
    ///
    /// # Errors
    /// As [`insert_before`](Self::insert_before).
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) -> Result<(), DomError> {
        self.insert_before(parent, child, None)
    }

    /// Inserts `child` among the children of `parent`, right before `before`
    /// or last if `before` is `None`. A child that already has a parent
    /// moves.
    ///
    /// # Errors
    /// - [`DomError::NoSuchNode`] if a node does not exist.
    /// - [`DomError::NotAParent`] if `parent` is a text node.
    /// - [`DomError::Cycle`] if `child` is the document node, `parent` or one
    ///   of its ancestors.
    /// - [`DomError::NotAChild`] if `before` is not a child of `parent`.
    /// - [`DomError::DocumentChild`] if `parent` is the document node and
    ///   `child` is text, or an element beside the one it already holds.
    /// - [`DomError::TooDeep`] if a node of `child`'s subtree would sit
    ///   deeper than [`MAX_DEPTH`].
    pub fn insert_before(
        &mut self,
        parent: NodeId,
        child: NodeId,
        before: Option<NodeId>,
    ) -> Result<(), DomError> {
        let depth = self.depth_as_child(parent, child)?;
        if let Some(before) = before {
            if !self.contains(before) {
                return Err(DomError::NoSuchNode);
            }
            if self.parent(before) != Some(parent) {
                return Err(DomError::NotAChild);
            }
            if before == child {
                return Ok(());
            }
        }
        if parent == self.root() && !self.fits_the_document_node(child) {
            return Err(DomError::DocumentChild);
        }
        if depth + self.height(child) > MAX_DEPTH {
            return Err(DomError::TooDeep);
        }
        self.place(parent, child, before);
        Ok(())
    }

    /// The depth `child` would have as a child of `parent`, or an error if it
    /// cannot be one.
    fn depth_as_child(&self, parent: NodeId, child: NodeId) -> Result<usize, DomError> {
        let parent_node = self.node(parent).ok_or(DomError::NoSuchNode)?;
        if matches!(parent_node.data, Data::Text(_)) {
            return Err(DomError::NotAParent);
        }
        if !self.contains(child) {
            return Err(DomError::NoSuchNode);
        }
        if child == self.root() {
            return Err(DomError::Cycle);
        }
        let mut depth = 0;
        for ancestor in self.with_ancestors(parent) {
            if ancestor == child {
                return Err(DomError::Cycle);
            }
            depth += 1;
        }
        Ok(depth)
    }

    /// Whether `child` is an element, and no other element is already a child
    /// of the document node.
    fn fits_the_document_node(&self, child: NodeId) -> bool {
        self.tag(child).is_some()
            && self
                .document_element()
                .is_none_or(|element| element == child)
    }

    /// Moves `child` to its new place, which is known to be valid, and
    /// reports the move to the change tracking and the form controls.
    fn place(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        let old_parent = self.parent(child);
        // Only radio groups and an open picker need the answer, so a tree
        // without them skips the walk up to the root.
        let was_connected =
            (!self.radios.is_empty() || self.open_select.is_some()) && self.is_connected(child);
        if old_parent.is_some() {
            self.changes.record_move(child);
        }
        self.detach(child.index);
        self.attach(parent.index, child.index, before.map(|before| before.index));
        self.control_moved(child, old_parent, was_connected);
    }

    /// Links the node `child`, which has no parent, into the children of
    /// `parent`.
    fn attach(&mut self, parent: u32, child: u32, next: Option<u32>) {
        let previous = match next {
            Some(next) => self.linked(next).previous_sibling,
            None => self.linked(parent).last_child,
        };
        let node = self.linked_mut(child);
        node.parent = Some(parent);
        node.previous_sibling = previous;
        node.next_sibling = next;
        match previous {
            Some(previous) => self.linked_mut(previous).next_sibling = Some(child),
            None => self.linked_mut(parent).first_child = Some(child),
        }
        match next {
            Some(next) => self.linked_mut(next).previous_sibling = Some(child),
            None => self.linked_mut(parent).last_child = Some(child),
        }
        // A child that brings dirt along is a dirty node below its new parent.
        let dirt = if self.linked(child).dirt.is_empty() {
            Dirt::CHILDREN
        } else {
            Dirt::CHILDREN | Dirt::DESCENDANT
        };
        self.mark(parent, dirt);
    }

    /// Unlinks a node from its parent and siblings, if it has a parent.
    fn detach(&mut self, index: u32) {
        let node = self.linked_mut(index);
        let Some(parent) = node.parent.take() else {
            return;
        };
        let previous = node.previous_sibling.take();
        let next = node.next_sibling.take();
        match previous {
            Some(previous) => self.linked_mut(previous).next_sibling = next,
            None => self.linked_mut(parent).first_child = next,
        }
        match next {
            Some(next) => self.linked_mut(next).previous_sibling = previous,
            None => self.linked_mut(parent).last_child = previous,
        }
        self.mark(parent, Dirt::CHILDREN);
    }

    /// Removes `node` and its whole subtree from the document and frees
    /// them. Their ids then name nothing.
    ///
    /// Does nothing for the document node and for a node that does not
    /// exist.
    pub fn remove(&mut self, node: NodeId) {
        if node == self.root() || !self.contains(node) {
            return;
        }
        self.control_removing(node);
        let parent = self.parent(node);
        self.detach(node.index);
        if let Some(parent) = parent {
            self.content_changed(parent);
        }
        let subtree: Vec<NodeId> = iter::once(node).chain(self.descendants(node)).collect();
        for freed in subtree {
            self.free_slot(freed);
            self.changes.record_removal(freed);
        }
    }
}

/// Relatives and traversal.
impl Dom {
    /// The parent of `node`, if it has one.
    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        self.relative(node, |node| node.parent)
    }

    /// The first child of `node`.
    pub fn first_child(&self, node: NodeId) -> Option<NodeId> {
        self.relative(node, |node| node.first_child)
    }

    /// The last child of `node`.
    pub fn last_child(&self, node: NodeId) -> Option<NodeId> {
        self.relative(node, |node| node.last_child)
    }

    /// The sibling after `node`.
    pub fn next_sibling(&self, node: NodeId) -> Option<NodeId> {
        self.relative(node, |node| node.next_sibling)
    }

    /// The sibling before `node`.
    pub fn previous_sibling(&self, node: NodeId) -> Option<NodeId> {
        self.relative(node, |node| node.previous_sibling)
    }

    /// The node that `link` names for `node`.
    fn relative(&self, node: NodeId, link: impl Fn(&Node) -> Option<u32>) -> Option<NodeId> {
        link(self.node(node)?).map(|index| self.id_of(index))
    }

    /// The children of `node`, first to last.
    pub fn children(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        iter::successors(self.first_child(node), |&child| self.next_sibling(child))
    }

    /// The nodes below `node`, in tree order, without `node` itself.
    pub fn descendants(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.descendants_with_depth(node).map(|(node, _)| node)
    }

    /// The [`descendants`](Self::descendants) of `node`, each with how many
    /// levels below `node` it sits: 1 for a child.
    pub(crate) fn descendants_with_depth(
        &self,
        node: NodeId,
    ) -> impl Iterator<Item = (NodeId, usize)> + '_ {
        let mut next = self
            .node(node)
            .and_then(|node| node.first_child)
            .map(|child| (child, 1));
        iter::from_fn(move || {
            let (current, depth) = next?;
            next = match self.linked(current).first_child {
                Some(child) => Some((child, depth + 1)),
                None => self.after_subtree(current, depth),
            };
            Some((self.id_of(current), depth))
        })
    }

    /// The node that follows the subtree of `index` in tree order, with its
    /// depth. `depth` counts from the node where the traversal began, which
    /// the walk does not leave.
    fn after_subtree(&self, index: u32, mut depth: usize) -> Option<(u32, usize)> {
        let mut node = self.linked(index);
        loop {
            if let Some(sibling) = node.next_sibling {
                return Some((sibling, depth));
            }
            depth -= 1;
            if depth == 0 {
                return None;
            }
            node = self.linked(node.parent?);
        }
    }

    /// `node`, its parent, and so on up to the top of its tree.
    pub(crate) fn with_ancestors(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        iter::successors(Some(node), |&node| self.parent(node))
    }

    /// Whether `node` is in the document, so that the document node is its
    /// topmost ancestor.
    pub(crate) fn is_connected(&self, node: NodeId) -> bool {
        self.with_ancestors(node).last() == Some(self.root())
    }

    /// How many ancestors `node` has.
    pub(crate) fn depth(&self, node: NodeId) -> usize {
        self.with_ancestors(node).skip(1).count()
    }

    /// How many levels the subtree of `node` reaches below it.
    fn height(&self, node: NodeId) -> usize {
        self.descendants_with_depth(node)
            .map(|(_, depth)| depth)
            .max()
            .unwrap_or(0)
    }
}
