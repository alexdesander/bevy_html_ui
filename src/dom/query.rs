//! Finding elements by id and by selector.

use super::{Dom, NodeId};
use crate::css::SelectorList;

impl Dom {
    /// The first element in tree order whose `id` is `id`. An empty `id`
    /// names no element.
    ///
    /// This walks the tree on every call. Keep the [`NodeId`] rather than
    /// looking it up every frame.
    pub fn element_by_id(&self, id: &str) -> Option<NodeId> {
        if id.is_empty() {
            return None;
        }
        self.descendants(self.root())
            .find(|&node| self.id(node) == Some(id))
    }

    /// The first element below `scope`, in tree order, that `selectors`
    /// matches.
    ///
    /// The selectors match against the whole document, as `querySelector`
    /// does. `scope` only limits where matches are looked for.
    pub fn query_selector(&self, scope: NodeId, selectors: &SelectorList) -> Option<NodeId> {
        self.descendants(scope)
            .find(|&node| selectors.matches_any(self, node))
    }

    /// Every element below `scope` that `selectors` matches, in tree order.
    /// The scope works as in [`query_selector`](Self::query_selector).
    pub fn query_selector_all(&self, scope: NodeId, selectors: &SelectorList) -> Vec<NodeId> {
        self.descendants(scope)
            .filter(|&node| selectors.matches_any(self, node))
            .collect()
    }
}
