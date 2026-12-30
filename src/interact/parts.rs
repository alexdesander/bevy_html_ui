//! Which part of a scrollbar or a slider is hovered or active. Their
//! pseudo-elements match `:hover` and `:active` by it.

use super::Interaction;
use crate::{Document, NodeId};

/// The hovered and the active part `P` of the scrollbars or the sliders of a
/// document, each with its element.
pub(super) struct PointedParts<P> {
    /// The part under the pointer.
    pub(super) hover: Option<(NodeId, P)>,
    /// The part that is held.
    pub(super) active: Option<(NodeId, P)>,
}

impl<P: Copy> PointedParts<P> {
    /// The elements of the parts, each once.
    pub(super) fn elements(&self) -> Vec<NodeId> {
        let parts = self.hover.iter().chain(&self.active);
        let mut elements: Vec<NodeId> = parts.map(|&(node, _)| node).collect();
        elements.dedup();
        elements
    }

    /// The hovered and the active part of `node`.
    pub(super) fn of(&self, node: NodeId) -> (Option<P>, Option<P>) {
        let of_node = |part: Option<(NodeId, P)>| {
            part.filter(|&(element, _)| element == node)
                .map(|(_, part)| part)
        };
        (of_node(self.hover), of_node(self.active))
    }
}

impl Document {
    /// Finds the hovered and active parts again, after the pointer moved or a
    /// press began or ended.
    pub(super) fn sync_parts(&mut self, state: &mut Interaction) {
        self.sync_scrollbar_parts(state);
        self.sync_slider_parts(state);
    }
}
