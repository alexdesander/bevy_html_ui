//! A filter that skips selectors whose ancestors an element cannot have.

use crate::{Dom, NodeId};

/// The Bloom filters of the ancestors of the last element that was styled.
///
/// The filter of a node has the bits of the tags, ids and classes of the
/// node and of all its ancestors. A selector that needs a bit that is not
/// there cannot match below that node.
#[derive(Default)]
pub(super) struct Ancestors {
    /// The nodes from the top of the tree down to the parent of the last
    /// element, each with its filter.
    path: Vec<(NodeId, u64)>,
    #[cfg(test)]
    pub(super) disabled: bool,
}

impl Ancestors {
    /// The filter of the parent of `node`.
    fn mask(&mut self, dom: &Dom, node: NodeId) -> u64 {
        #[cfg(test)]
        if self.disabled {
            return u64::MAX;
        }
        let Some(parent) = dom.parent(node) else {
            return 0;
        };
        if let Some(&(last, mask)) = self.path.last()
            && last == parent
        {
            return mask;
        }
        // Keep the part of the path that is above `node` too, and replace the
        // rest. Incremental styling can jump across any number of levels.
        let old = self.path.len();
        let mut shared = 0;
        let mut next = Some(parent);
        while let Some(up) = next {
            if let Some(position) = self.path[..old].iter().rposition(|&(id, _)| id == up) {
                shared = position + 1;
                break;
            }
            self.path.push((up, 0));
            next = dom.parent(up);
        }
        self.path.drain(shared..old);
        self.path[shared..].reverse();
        let mut mask = self.path[..shared].last().map_or(0, |&(_, mask)| mask);
        for (id, bits) in &mut self.path[shared..] {
            mask |= dom.element_mask(*id);
            *bits = mask;
        }
        mask
    }

    /// Whether `node` may have the ancestors whose bits are in `needed`.
    ///
    /// `mask` caches the filter for `node` across calls. It is only computed
    /// for the first selector that needs an ancestor.
    pub(super) fn may_hold(
        &mut self,
        dom: &Dom,
        node: NodeId,
        mask: &mut Option<u64>,
        needed: u64,
    ) -> bool {
        needed == 0 || needed & !*mask.get_or_insert_with(|| self.mask(dom, node)) == 0
    }
}
