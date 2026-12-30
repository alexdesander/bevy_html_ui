//! Which boxes a change of the tree or of the styles affects: those whose
//! content is boxed again, and those that keep their boxes but are laid out
//! or painted again.

use std::collections::HashSet;

use super::Document;
use crate::{
    NodeId, Owner,
    css::values::Display,
    layout::{BoxKind, Refresh},
    style::invalidate::{self, Changes, Damage},
};

/// How the box tree is brought up to date.
pub(super) enum BoxUpdate {
    /// All boxes are built anew.
    Whole,
    /// The boxes of these elements are filled again, outer ones first. The
    /// list may be empty.
    Refill(Vec<NodeId>),
}

impl BoxUpdate {
    /// Whether all boxes stay.
    pub(super) fn keeps_boxes(&self) -> bool {
        matches!(self, BoxUpdate::Refill(nodes) if nodes.is_empty())
    }
}

/// Where the box of a node goes.
enum Container {
    /// Into the box of this element.
    Box(NodeId),
    /// To the top of the tree. A change there boxes everything again.
    Root,
    /// Nowhere, because the node is not rendered.
    Hidden,
}

impl Document {
    /// How `changes` change the boxes. The old boxes of `stale` go, so none
    /// of them is filled again: such an element gets a new box with its
    /// content.
    pub(super) fn box_update(&self, changes: &Changes, stale: &HashSet<Owner>) -> BoxUpdate {
        if self.laid_out_with.is_none()
            || self.boxes.root().is_none()
            // A layout that ran out of steps left boxes in an unknown state.
            || self.boxes.out_of_steps
        {
            return BoxUpdate::Whole;
        }
        let mut nodes = Vec::new();
        for container in self.changed_containers(changes, stale) {
            match container {
                Container::Box(node) => nodes.push(node),
                Container::Root => return BoxUpdate::Whole,
                Container::Hidden => {}
            }
        }
        nodes.sort_by_cached_key(|&node| (self.dom.depth(node), node.index()));
        nodes.dedup();
        BoxUpdate::Refill(nodes)
    }

    /// Where the content that `changes` add, remove or box otherwise goes.
    fn changed_containers(&self, changes: &Changes, stale: &HashSet<Owner>) -> Vec<Container> {
        let mut found = Vec::new();
        for &node in &changes.children {
            if self.dom.contains(node) {
                found.push(self.container_of_children(node, stale));
            }
        }
        for &(owner, damage) in &changes.damaged {
            if damage == Damage::Boxes && self.dom.contains(owner.node()) {
                found.push(self.container_of(owner, stale));
            }
        }
        for &text in &changes.texts {
            let Some(content) = self.dom.text(text) else {
                continue;
            };
            // The boxes stay if the text renders in an inline root before and
            // after the change. Then only that root changes.
            if invalidate::renders(content) && !self.boxes.inline_roots(text).is_empty() {
                continue;
            }
            if let Some(parent) = self.dom.parent(text) {
                found.push(self.container_of_children(parent, stale));
            }
        }
        found
    }

    /// Where the box of `owner` goes: into that of its nearest ancestor which
    /// has a box that is not `stale`. Nowhere if an ancestor has
    /// `display: none`.
    fn container_of(&self, owner: Owner, stale: &HashSet<Owner>) -> Container {
        let mut found = None;
        let mut next = owner.parent(&self.dom).map(Owner::node);
        while let Some(parent) = next {
            if parent == self.dom.root() {
                return found.unwrap_or(Container::Root);
            }
            if self.is_hidden(parent) {
                return Container::Hidden;
            }
            if found.is_none()
                && !stale.contains(&parent.into())
                && self.boxes.box_of(parent).is_some()
            {
                found = Some(Container::Box(parent));
            }
            next = self.dom.parent(parent);
        }
        Container::Hidden
    }

    /// Where the boxes of the children of `node` go: into its own box if it
    /// has one. The children of a `stale` element are boxed with it, so they
    /// need no container.
    fn container_of_children(&self, node: NodeId, stale: &HashSet<Owner>) -> Container {
        if node == self.dom.root() {
            Container::Root
        } else if stale.contains(&node.into()) || self.is_hidden(node) {
            Container::Hidden
        } else if self.boxes.box_of(node).is_some() {
            Container::Box(node)
        } else {
            self.container_of(node.into(), stale)
        }
    }

    /// Whether the element `node` has no style or `display: none`, so that
    /// neither it nor its descendants have a box.
    fn is_hidden(&self, node: NodeId) -> bool {
        self.styles
            .get(node, None)
            .is_none_or(|style| style.display == Display::None)
    }

    /// Marks what `changes` change in the boxes that stay: the caches that
    /// layout must clear, the inline roots whose text it must read again, and
    /// the boxes that paint must paint again.
    pub(super) fn apply_damage(&mut self, changes: &Changes) {
        for &field in &changes.fields {
            if let Some(id) = self.boxes.box_of(field) {
                for root in self.boxes.styled_roots(id) {
                    self.boxes.refresh(root, Refresh::Reshape);
                }
            }
        }
        for &(owner, damage) in &changes.damaged {
            let refresh = match damage {
                Damage::Layout => Refresh::Relayout,
                Damage::Paint => Refresh::Rewalk,
                Damage::None | Damage::Boxes => continue,
            };
            if self.dom.contains(owner.node()) {
                self.apply_new_style(owner, refresh);
            }
        }
        for &text in &changes.texts {
            for root in self.boxes.inline_roots(text).to_vec() {
                self.boxes.refresh(root, Refresh::Reshape);
            }
        }
        if changes.decorations {
            self.boxes.refresh_all(Refresh::Rewalk);
        }
    }

    /// Marks the box of `owner`, whose new style needs `refresh`, and the
    /// inline roots that read the style.
    fn apply_new_style(&mut self, owner: Owner, refresh: Refresh) {
        let Some(id) = self.boxes.box_of(owner) else {
            for root in self.boxes.inline_roots(owner).to_vec() {
                self.boxes.refresh(root, refresh);
            }
            return;
        };
        if self.kept.is_some() {
            self.boxes.changed.boxes.push(id);
        }
        if refresh == Refresh::Relayout {
            self.boxes.invalidate_style(id);
            // An inline root keeps a list of its atomic inlines, with the
            // vertical alignment and the kind of each.
            if let Some(parent) = self.boxes.get(id).parent
                && self.boxes.get(parent).kind == BoxKind::InlineRoot
            {
                self.boxes.refresh(parent, Refresh::Relayout);
            }
        }
        for root in self.boxes.styled_roots(id) {
            self.boxes.refresh(root, refresh);
        }
    }
}
