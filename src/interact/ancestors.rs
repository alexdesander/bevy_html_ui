//! An element and its ancestors, which events, hover and focus follow.

use crate::{Document, ElementState, NodeId};

impl Document {
    /// `target` and its ancestors, without the document node.
    pub(super) fn chain(&self, target: Option<NodeId>) -> Vec<NodeId> {
        let dom = self.dom();
        std::iter::successors(target, |&node| dom.parent(node))
            .filter(|&node| dom.tag(node).is_some())
            .collect()
    }

    /// `chain`, then the controls of the labels in it. A label shares its
    /// `:hover` and `:active` with its control.
    pub(super) fn with_labeled(&self, mut chain: Vec<NodeId>) -> Vec<NodeId> {
        let dom = self.dom();
        for at in 0..chain.len() {
            if let Some(control) = dom.labeled_control(chain[at])
                && !chain.contains(&control)
            {
                chain.push(control);
            }
        }
        chain
    }

    /// Whether `node` or an ancestor is disabled.
    pub(super) fn disabled(&self, node: NodeId) -> bool {
        let dom = self.dom();
        std::iter::successors(Some(node), |&node| dom.parent(node))
            .any(|node| dom.state(node).contains(ElementState::DISABLED))
    }

    /// The nearest element that is `a`, `b` or an ancestor of both.
    pub(super) fn common_ancestor(&self, a: NodeId, b: NodeId) -> Option<NodeId> {
        let ours = self.chain(Some(a));
        self.chain(Some(b))
            .into_iter()
            .find(|node| ours.contains(node))
    }
}
