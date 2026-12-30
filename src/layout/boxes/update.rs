//! Updates the box tree after a change without building it again.
//!
//! The box of an element whose content changed is filled again in place and
//! keeps its id. The boxes of the elements in it that did not change are taken
//! over with everything in them, and with taffy's caches. The other old boxes
//! are freed. Their shaped text is kept for new inline roots with the same
//! content.

use std::collections::HashSet;

use super::{BoxId, BoxKind, BoxTree, LayoutBox, SplitElement};
use crate::{
    Dom, NodeId, Owner,
    css::values::Display,
    layout::{Shaped, inline::InlineItem},
    style::Styles,
};

impl BoxTree {
    /// Fills the boxes of the elements `nodes` again from their content. The
    /// elements must come after the ones around them.
    ///
    /// Boxes of elements in the old content are taken over where `keep` allows
    /// it. Elements without a box, or whose box was built by this call, are
    /// passed over. Returns the shaped text of the boxes that are gone.
    pub(crate) fn rebuild(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        nodes: &[NodeId],
        keep: &dyn Fn(Owner) -> bool,
    ) -> Shaped {
        let mut shaped = Shaped::default();
        let mut dead: Vec<BoxId> = Vec::new();
        self.created = Some(HashSet::new());
        for &node in nodes {
            let Some(id) = self.box_of(node) else {
                continue;
            };
            if self
                .created
                .as_ref()
                .is_some_and(|created| created.contains(&id))
            {
                continue;
            }
            self.refill(dom, styles, id, keep, &mut shaped, &mut dead);
        }
        self.created = None;
        // Only now, so that no box built above took the id of a dead one.
        self.release_ids(dead);
        shaped
    }

    /// Fills the box `id` of an element again; see [`rebuild`](Self::rebuild).
    fn refill(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        id: BoxId,
        keep: &dyn Fn(Owner) -> bool,
        shaped: &mut Shaped,
        dead: &mut Vec<BoxId>,
    ) {
        let old = std::mem::take(&mut self.get_mut(id).children);
        let mut offered = self.element_boxes(&old);
        offered.retain(|&(node, _)| keep(node));
        self.reusable.extend(offered.iter().copied());
        if let Some(run) = self.split_runs.remove(&id) {
            self.split_owner[run].fill(None);
        }
        self.release_inline(id, shaped);
        let atomic = self.get(id).kind == BoxKind::Atomic;
        if let Some(node) = self.get(id).node
            && let Some(style) = styles.of(node)
            && style.display != Display::None
        {
            self.fill(dom, styles, id, node, style, atomic);
        }
        // `reusable` does not hold the boxes that were taken over.
        let taken: HashSet<BoxId> = offered
            .iter()
            .filter(|(node, child)| self.reusable.get(node) != Some(child))
            .map(|&(_, child)| child)
            .collect();
        self.reusable.clear();
        self.free_boxes(old, &taken, shaped, dead);
        self.invalidate(id);
    }

    /// The boxes of elements among `children` and directly in the anonymous
    /// boxes among them.
    fn element_boxes(&self, children: &[BoxId]) -> Vec<(Owner, BoxId)> {
        let mut found = Vec::new();
        for &child in children {
            match self.get(child).node {
                Some(node) => found.push((node, child)),
                None => found.extend(
                    self.get(child)
                        .children
                        .iter()
                        .filter_map(|&inner| Some((self.get(inner).node?, inner))),
                ),
            }
        }
        found
    }

    /// Frees `boxes` and everything in them, except for the boxes `taken` with
    /// what is in those. Adds the freed ones to `dead`; their ids must go to
    /// [`release_ids`](Self::release_ids).
    pub(super) fn free_boxes(
        &mut self,
        boxes: Vec<BoxId>,
        taken: &HashSet<BoxId>,
        shaped: &mut Shaped,
        dead: &mut Vec<BoxId>,
    ) {
        let mut stack = boxes;
        while let Some(id) = stack.pop() {
            if taken.contains(&id) {
                continue;
            }
            stack.extend(std::mem::take(&mut self.get_mut(id).children));
            self.free_box(id, shaped);
            dead.push(id);
        }
    }

    /// Forgets the box `id`, whose children are gone, and keeps its text in
    /// `shaped`.
    fn free_box(&mut self, id: BoxId, shaped: &mut Shaped) {
        self.release_inline(id, shaped);
        if let Some(owner) = self.get(id).node {
            let node = owner.node();
            // The element may have a new box already.
            if owner.pseudo().is_some() {
                if self.pseudo_boxes.get(&owner) == Some(&id) {
                    self.pseudo_boxes.remove(&owner);
                }
            } else if let Some(slot) = self.by_node.get_mut(node.index())
                && *slot == Some((node.generation(), id))
            {
                *slot = None;
            }
        }
        self.split_in.remove(&id);
        self.replaced.remove(&id);
        self.controls.remove(&id);
        *self.get_mut(id) = LayoutBox::new(BoxKind::Block, None, false, 0);
    }

    /// Takes the inline layout out of the box `id`, keeps its text in
    /// `shaped`, and forgets which nodes it held.
    fn release_inline(&mut self, id: BoxId, shaped: &mut Shaped) {
        let Some(inline) = self.get_mut(id).inline.take() else {
            return;
        };
        for item in &inline.items {
            if let InlineItem::Open { node, .. } | InlineItem::Text(node) | InlineItem::Br(node) =
                *item
                && let Some(roots) = self.inline_nodes.get_mut(&node)
            {
                roots.retain(|&root| root != id);
                if roots.is_empty() {
                    self.inline_nodes.remove(&node);
                }
            }
        }
        shaped.add(*inline);
    }

    /// Lets new boxes take the ids of the freed boxes `dead`.
    pub(super) fn release_ids(&mut self, dead: Vec<BoxId>) {
        self.compact_chain(&dead.iter().copied().collect());
        self.free.extend(dead);
    }

    /// Removes the split elements whose content is gone, because its box is in
    /// `dead` or was filled again, and numbers the others anew.
    fn compact_chain(&mut self, dead: &HashSet<BoxId>) {
        let alive = |owner: &Option<BoxId>| owner.is_some_and(|owner| !dead.contains(&owner));
        if self.split_owner.iter().all(alive) {
            return;
        }
        // By old index, the new one.
        let mut renumbered: Vec<Option<u32>> = Vec::with_capacity(self.split_chain.len());
        let mut chain = Vec::new();
        let mut owners = Vec::new();
        for (index, owner) in self.split_owner.iter().enumerate() {
            if !alive(owner) {
                renumbered.push(None);
                continue;
            }
            renumbered.push(Some(chain.len() as u32));
            let SplitElement { element, parent } = self.split_chain[index];
            chain.push(SplitElement {
                element,
                parent: parent.and_then(|parent| renumbered[parent as usize]),
            });
            owners.push(*owner);
        }
        self.split_runs.clear();
        for (index, owner) in owners.iter().enumerate() {
            if let Some(owner) = owner {
                // The entries of a box follow each other.
                let run = self.split_runs.entry(*owner).or_insert(index..index);
                run.end = index + 1;
            }
        }
        self.split_chain = chain;
        self.split_owner = owners;
        self.split_in.retain(
            |_, index| match renumbered.get(*index as usize).copied().flatten() {
                Some(new) => {
                    *index = new;
                    true
                }
                None => false,
            },
        );
    }
}
