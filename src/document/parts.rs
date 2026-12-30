//! Which parts of scrollbars and sliders the pointer hovers or presses.

use super::Document;
use crate::{
    NodeId,
    layout::{ScrollbarPart, SliderPart},
};

impl Document {
    /// Which part of the scrollbars of the scroll container `node` is hovered
    /// and which is active, as `:hover` and `:active` after their
    /// pseudo-elements match.
    pub fn scrollbar_part(&self, node: NodeId) -> ScrollbarPart {
        self.scrollbar_parts.get(&node).copied().unwrap_or_default()
    }

    /// Which part of the range slider `node` is hovered and which is active, as
    /// `:hover` and `:active` after its pseudo-elements match.
    pub fn slider_part(&self, node: NodeId) -> SliderPart {
        self.slider_parts.get(&node).copied().unwrap_or_default()
    }

    /// Sets the hovered and the active part of the scrollbars of the scroll
    /// container `node`, or of the viewport for [`scroller`](Self::scroller).
    /// The next styling pass styles them again.
    pub(crate) fn set_scrollbar_part(&mut self, node: NodeId, part: ScrollbarPart) {
        if !self.dom.owns(node) || self.scrollbar_part(node) == part {
            return;
        }
        if part == ScrollbarPart::default() {
            self.scrollbar_parts.remove(&node);
        } else {
            self.scrollbar_parts.insert(node, part);
        }
        self.parts_changed.push(node);
    }

    /// Sets the hovered and the active part of the slider `node`. The next
    /// styling pass styles them again.
    pub(crate) fn set_slider_part(&mut self, node: NodeId, part: SliderPart) {
        if !self.dom.owns(node) || self.slider_part(node) == part {
            return;
        }
        if part == SliderPart::default() {
            self.slider_parts.remove(&node);
        } else {
            self.slider_parts.insert(node, part);
        }
        self.parts_changed.push(node);
    }
}
