//! The boxes of the top layer: the pickers of open selects.

use std::collections::HashSet;

use super::{BoxId, BoxKind, BoxTree};
use crate::{
    Dom, NodeId, Owner,
    css::{PseudoElement, values::Display},
    layout::Shaped,
    style::Styles,
};

impl BoxTree {
    /// Makes the boxes of the top layer anew: those of the picker of the
    /// select `open`, if the select has a box and the picker is displayed.
    ///
    /// The shaped text of the old boxes goes into `shaped`. When the top layer
    /// closes, it is kept for the next one instead: a picker that opens again
    /// mostly shows the same text.
    pub(crate) fn sync_top_layer(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        open: Option<NodeId>,
        shaped: &mut Shaped,
    ) {
        let mut dead = Vec::new();
        let mut freed = Shaped::default();
        for (_, picker) in std::mem::take(&mut self.top_layer) {
            self.free_boxes(vec![picker], &HashSet::new(), &mut freed, &mut dead);
        }
        let was_open = !dead.is_empty();
        self.release_ids(dead);
        if let Some(select) = open {
            self.build_picker(dom, styles, select);
        }
        let is_open = !self.top_layer.is_empty();
        if was_open || is_open {
            self.top_layer_dirty = true;
            self.changed.top_layer = true;
        }
        if is_open {
            shaped.append(std::mem::take(&mut self.top_layer_shaped));
            shaped.append(freed);
        } else if was_open {
            self.top_layer_shaped = freed;
        }
    }

    /// Adds the picker of `select` to the top layer.
    fn build_picker(&mut self, dom: &Dom, styles: &Styles, select: NodeId) {
        let Some(anchor) = self.box_of(select) else {
            return;
        };
        let owner = Owner::pseudo_of(select, PseudoElement::Picker);
        let depth = self.get(anchor).depth + 1;
        if let Some(style) = styles.of(owner)
            && style.display != Display::None
            && self.fits(depth)
        {
            let picker = self.push(BoxKind::Block, Some(owner), false, depth);
            self.fill(dom, styles, picker, owner, style, false);
            self.top_layer.push((select, picker));
        }
    }

    /// Whether the box `id` is a picker.
    pub(crate) fn is_top_layer(&self, id: BoxId) -> bool {
        self.top_layer.iter().any(|&(_, picker)| picker == id)
    }

    /// Whether the box `id` is a picker or in one.
    pub(crate) fn in_top_layer(&self, id: BoxId) -> bool {
        self.self_and_ancestors(id).any(|id| self.is_top_layer(id))
    }

    /// The box of the picker of `select`, while it is open.
    pub(crate) fn picker_box(&self, select: NodeId) -> Option<BoxId> {
        let found = self.top_layer.iter().find(|&&(open, _)| open == select);
        found.map(|&(_, picker)| picker)
    }
}
