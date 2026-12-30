//! Marks what layout must do again after a change.

use super::{BoxId, BoxKind, BoxTree, Refresh};
use crate::{
    NodeId,
    layout::replaced::depends_on_natural,
    style::{ComputedStyle, Styles},
};

impl BoxTree {
    /// Clears the cache of the box `id` and of all boxes around it: its layout
    /// changed, and theirs follows from it.
    pub(crate) fn invalidate(&mut self, id: BoxId) {
        self.layout_dirty = true;
        let mut next = Some(id);
        while let Some(id) = next {
            let layout_box = self.get_mut(id);
            layout_box.invalidate();
            next = layout_box.parent;
        }
    }

    fn invalidate_all(&mut self) {
        self.layout_dirty = true;
        for layout_box in &mut self.boxes {
            layout_box.invalidate();
        }
    }

    /// Notes that the box `id` has a new style.
    ///
    /// The style of a box without children may leave the layout around its
    /// parent as it is. Layout finds that out later.
    pub(crate) fn invalidate_style(&mut self, id: BoxId) {
        let layout_box = self.get(id);
        if !self.layout_dirty && layout_box.kind == BoxKind::Block && layout_box.children.is_empty()
        {
            self.restyled.push((layout_box.parent, id));
        } else {
            self.invalidate(id);
        }
    }

    /// Notes that the content of the inline root `id` needs `refresh` before
    /// layout reads it.
    pub(crate) fn refresh(&mut self, id: BoxId, refresh: Refresh) {
        if self.get(id).inline.is_none() {
            return;
        }
        if refresh == Refresh::Relayout {
            self.invalidate(id);
        }
        self.pending.push((id, refresh));
    }

    /// Notes that the content of every inline root needs `refresh`.
    pub(crate) fn refresh_all(&mut self, refresh: Refresh) {
        for index in 0..self.boxes.len() {
            if self.boxes[index].inline.is_some() {
                self.pending.push((BoxId(index as u32), refresh));
            }
        }
        if refresh == Refresh::Relayout {
            self.recent.clear();
            self.invalidate_all();
        }
    }

    /// Gives the boxes of replaced elements the sizes of their images, which
    /// `shown` knows, and invalidates those whose layout depends on them.
    ///
    /// Does nothing unless a size may have changed (`other_sizes`) or a box is
    /// new.
    pub(crate) fn set_image_sizes(
        &mut self,
        styles: &Styles,
        other_sizes: bool,
        shown: impl Fn(NodeId, &ComputedStyle) -> Option<(u32, u32)>,
    ) {
        if !std::mem::take(&mut self.unsized_replaced) && !other_sizes {
            return;
        }
        let mut replaced = std::mem::take(&mut self.replaced);
        for (&id, old) in &mut replaced {
            let Some((node, style)) = self
                .get(id)
                .node
                .and_then(|node| Some((node.node(), styles.of(node)?)))
            else {
                continue;
            };
            let new = shown(node, style);
            if std::mem::replace(old, new) != new
                && depends_on_natural(style, self.flex_container(styles, id).is_some())
            {
                self.invalidate(id);
            }
        }
        self.replaced = replaced;
    }
}
