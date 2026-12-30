//! The debug highlight: the boxes of one element, drawn above the document.

use super::{Document, geometry::owner_of, paint::change_of_items};
use crate::{
    NodeId,
    css::PseudoElement,
    paint::{self, Item, Splice},
};

impl Document {
    /// Highlights the boxes of an element or pseudo-element above the document
    /// at the next [`update`](Self::update). `None` clears the highlight.
    pub fn set_debug_highlight(&mut self, target: Option<(NodeId, Option<PseudoElement>)>) {
        let target = target.filter(|&(node, _)| self.dom.tag(node).is_some());
        if self.debug_highlight != target {
            self.debug_highlight = target;
            self.highlight_stale = true;
        }
    }

    /// The element or pseudo-element that is highlighted, if it still exists.
    pub fn debug_highlight(&self) -> Option<(NodeId, Option<PseudoElement>)> {
        self.debug_highlight
            .filter(|&(node, _)| self.dom.contains(node))
    }

    /// The items that draw the highlight over the list painted from `kept`.
    pub(super) fn highlight_items(&self, kept: &paint::Kept) -> Vec<Item> {
        let Some((node, pseudo)) = self.debug_highlight else {
            return Vec::new();
        };
        let owner = owner_of(node, pseudo);
        let scene = paint::KeptScene::new(&self.dom, &self.boxes, &self.styles, kept.scene());
        let scale = self.viewport.scale;
        match paint::inspect(&scene, &self.boxes, owner, scale) {
            Some(inspection) => inspection.highlight(owner, scale, kept),
            None => Vec::new(),
        }
    }

    /// Draws the highlight anew at the end of the display list.
    ///
    /// `from` and `old_len` are the revision and the number of items of the
    /// list before this update. The change of the list is relative to them.
    pub(super) fn patch_highlight(&mut self, from: u64, old_len: usize) {
        let Some(kept) = &self.kept else { return };
        let items = self.highlight_items(kept);
        let list = &mut self.display_list;
        let start = list.items.len() - list.highlight;
        if list.items[start..] == items {
            return;
        }
        let old = old_len - list.highlight..old_len;
        list.set_highlight(items);
        if list.revision == from {
            list.change = Some(change_of_items(from, Vec::new()));
            list.revision = from.wrapping_add(1);
            self.work.painted += 1;
        }
        if let Some(change) = &mut list.change {
            change.splices.push(Splice {
                old,
                new: start..list.items.len(),
            });
        }
    }
}
