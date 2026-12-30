//! The layout of the top layer: the pickers of open selects, which sit over
//! the document and are placed against the viewport.

use taffy::{AvailableSpace, Size, compute_root_layout};

use super::{BoxId, BoxTree, LayoutWork, Rect, style::extent};
use crate::{NodeId, css::values::Overflow, style::Styles};

/// The room above and below a select for its picker, in CSS px.
struct Room {
    above: f32,
    below: f32,
}

impl BoxTree {
    /// Lays out the pickers of the top layer and places them.
    ///
    /// A picker goes under the border box of its select, or above it if there
    /// is room only there. It is at least as wide as the select and at most as
    /// wide as the viewport.
    ///
    /// The select is where it shows: moved by the scroll offsets around it.
    /// If transforms move it, `transformed` is its bounding box through those.
    pub(crate) fn lay_out_top_layer(
        &mut self,
        styles: &Styles,
        work: &mut LayoutWork,
        transformed: Option<Rect>,
    ) {
        for index in 0..self.top_layer.len() {
            let (select, picker) = self.top_layer[index];
            let Some(shown) = self.scrolled_rect(select) else {
                continue;
            };
            let anchor = transformed.unwrap_or(shown);
            let room = Room {
                above: anchor.y,
                below: self.viewport_size.1 - (anchor.y + anchor.height),
            };
            let size = self.size_picker(picker, &anchor, &room, styles, work);
            self.place_picker(picker, size, &anchor, &room);
        }
    }

    /// The border box of the element `node`, moved by the scroll offsets of
    /// the elements around it.
    fn scrolled_rect(&self, node: NodeId) -> Option<Rect> {
        let mut rect = self.get(self.box_of(node)?).rect?;
        for (&scroller, &(x, y)) in &self.scroll_offsets {
            if scroller != node && self.contains_box_of(scroller, node) {
                rect.x -= x;
                rect.y -= y;
            }
        }
        Some(rect)
    }

    /// Whether the box of the element `outer` is around that of `inner`.
    fn contains_box_of(&self, outer: NodeId, inner: NodeId) -> bool {
        let (Some(outer), Some(inner)) = (self.box_of(outer), self.box_of(inner)) else {
            return false;
        };
        self.self_and_ancestors(inner)
            .skip(1)
            .any(|ancestor| ancestor == outer)
    }

    /// Lays out the box `picker` for a select at `anchor`, and returns its
    /// size.
    ///
    /// Recorded from Chromium: a picker with `overflow-y: auto` is as wide as
    /// its content with a scrollbar, though the scrollbar shows only if the
    /// picker is taller than the room on both sides.
    fn size_picker(
        &mut self,
        picker: BoxId,
        anchor: &Rect,
        room: &Room,
        styles: &Styles,
        work: &mut LayoutWork,
    ) -> Size<f32> {
        let auto = self
            .get(picker)
            .node
            .and_then(|owner| styles.of(owner))
            .is_some_and(|style| style.overflow_y == Overflow::Auto);
        self.set_picker_bar(picker, auto);
        let natural = self.lay_out_picker(picker, AvailableSpace::MaxContent, styles, work);
        let scrolls = auto && natural.height > room.below.max(room.above);
        self.set_picker_bar(picker, scrolls);
        let width = natural.width.max(anchor.width).min(self.viewport_size.0);
        if width == natural.width && scrolls == auto {
            return natural;
        }
        self.lay_out_picker(picker, AvailableSpace::Definite(width), styles, work)
    }

    /// Shows or hides the vertical scrollbar of the box `picker`.
    fn set_picker_bar(&mut self, picker: BoxId, shown: bool) {
        let layout_box = self.get_mut(picker);
        let bars = [false, shown];
        if layout_box.bars != bars {
            layout_box.bars = bars;
            layout_box.cache.clear();
        }
    }

    fn lay_out_picker(
        &mut self,
        picker: BoxId,
        width: AvailableSpace,
        styles: &Styles,
        work: &mut LayoutWork,
    ) -> Size<f32> {
        self.run_layout(styles, work, |tree| {
            let space = Size {
                width,
                height: AvailableSpace::MaxContent,
            };
            compute_root_layout(tree, picker.into(), space);
            tree.restore_atomics(picker);
        });
        self.get(picker).layout.size
    }

    /// Places the box `picker` of `size` below or above `anchor`.
    ///
    /// It starts at the left edge of the select, or ends at the right edge if
    /// it would not fit into the viewport. Recorded from Chromium: one that is
    /// too tall for both sides fills the larger one with its border box.
    fn place_picker(&mut self, picker: BoxId, size: Size<f32>, anchor: &Rect, room: &Room) {
        let bottom = anchor.y + anchor.height;
        let (height, top) = if size.height <= room.below {
            (size.height, bottom)
        } else if room.below >= room.above {
            (room.below.max(0.0), bottom)
        } else if size.height <= room.above {
            (size.height, anchor.y - size.height)
        } else {
            (room.above.max(0.0), 0.0)
        };
        let mut left = anchor.x;
        if left + size.width > self.viewport_size.0 {
            left = anchor.x + anchor.width - size.width;
        }
        let layout = &mut self.get_mut(picker).layout;
        layout.size.height = height;
        layout.location = taffy::Point {
            x: extent(left.max(0.0)),
            // It may be negative, as the select itself may be scrolled out at
            // the top.
            y: if top.is_finite() { top } else { 0.0 },
        };
        self.place_top_layer(picker);
    }

    /// Sets the rectangles of the box `root` of the top layer and of the boxes
    /// in it, from their layouts.
    fn place_top_layer(&mut self, root: BoxId) {
        let mut stack = vec![(root, 0.0, 0.0)];
        while let Some((id, origin_x, origin_y)) = stack.pop() {
            let rect = self.set_rect(id, origin_x, origin_y);
            let layout_box = self.get(id);
            let in_flow = layout_box
                .children
                .iter()
                .filter(|&&child| !self.get(child).out_of_flow);
            stack.extend(
                in_flow
                    .chain(&layout_box.hoisted)
                    .map(|&child| (child, rect.x, rect.y)),
            );
        }
    }
}
