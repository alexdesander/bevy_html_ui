//! The order of the tree, which stacking contexts with the same `z-index` are
//! sorted by.
//!
//! It is what CSS Flexbox 5.4 calls order-modified document order: the order
//! of the document, but with flex items in the order that their `order` gives.
//! The box tree already holds its children in that order.

use std::collections::HashMap;

use super::{Scene, layering::Unit};
use crate::{Owner, layout::BoxTree};

/// The place of each node and box in the order of the tree.
pub(super) struct TreeOrder {
    /// By node index.
    nodes: Vec<u32>,
    pseudo_elements: HashMap<Owner, u32>,
    /// By box index, the place in the box tree. The ids of the boxes would not
    /// do, as they depend on when each box was made.
    boxes: Vec<u32>,
}

impl Scene<'_> {
    /// The place of `unit` in the order of the tree, for sorting.
    pub(super) fn tree_order(&self, unit: Unit) -> (u32, u32, u32) {
        let order = self.tree_order.get_or_init(|| self.find_tree_order());
        let node = self
            .node(unit)
            .and_then(|owner| match owner.pseudo() {
                None => order.nodes.get(owner.node().index()).copied(),
                Some(_) => order.pseudo_elements.get(&owner).copied(),
            })
            .unwrap_or(u32::MAX);
        match unit {
            Unit::Box(id) => (node, order.boxes[id.index()], 0),
            Unit::Span(root, span) => (node, order.boxes[root.index()], span),
        }
    }

    fn find_tree_order(&self) -> TreeOrder {
        let (nodes, pseudo_elements) = self.node_places();
        TreeOrder {
            nodes,
            pseudo_elements,
            boxes: box_places(self.boxes),
        }
    }

    /// The place of each node by index, and of each pseudo-element, which
    /// comes before or after the content of its element.
    fn node_places(&self) -> (Vec<u32>, HashMap<Owner, u32>) {
        let sibling_places = sibling_places(self.boxes);
        let mut nodes = Vec::new();
        let mut pseudo_elements = HashMap::new();
        let mut stack = vec![Owner::from(self.dom.root())];
        let mut place = 0;
        while let Some(owner) = stack.pop() {
            if owner.pseudo().is_some() {
                pseudo_elements.insert(owner, place);
                place += 1;
                continue;
            }
            let node = owner.node();
            if node.index() >= nodes.len() {
                nodes.resize(node.index() + 1, u32::MAX);
            }
            nodes[node.index()] = place;
            place += 1;

            let first = stack.len();
            stack.extend(owner.children(self.dom, self.styles));
            let children = &mut stack[first..];
            let is_flex_container = || {
                let id = self.boxes.box_of(node);
                id.is_some_and(|id| self.is_flex_container(id))
            };
            if children.len() > 1 && is_flex_container() {
                // A child without a box of its own is text, which has no
                // descendants to order.
                children.sort_by_key(|&child| {
                    self.boxes
                        .box_of(child)
                        .map_or(u32::MAX, |id| sibling_places[id.index()])
                });
            }
            children.reverse();
        }
        (nodes, pseudo_elements)
    }
}

/// The place of each box of the document in the box tree, by index.
fn box_places(boxes: &BoxTree) -> Vec<u32> {
    let mut places = vec![u32::MAX; boxes.boxes.len()];
    let mut stack: Vec<_> = boxes.root().into_iter().collect();
    let mut place = 0;
    while let Some(id) = stack.pop() {
        places[id.index()] = place;
        place += 1;
        stack.extend(boxes.get(id).children.iter().rev());
    }
    places
}

/// The place of each box among its siblings, by index.
fn sibling_places(boxes: &BoxTree) -> Vec<u32> {
    let mut places = vec![u32::MAX; boxes.boxes.len()];
    for layout_box in &boxes.boxes {
        for (place, child) in layout_box.children.iter().enumerate() {
            places[child.index()] = place as u32;
        }
    }
    places
}
