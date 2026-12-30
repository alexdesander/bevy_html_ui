//! taffy's tree traits.
//!
//! They give taffy the children, the style and the cache of a box, and send
//! the layout of a child back to [`LayoutTree::compute_cached`].

use taffy::{
    BlockContext, CacheTree, LayoutBlockContainer, LayoutContainingBlock, LayoutFlexboxContainer,
    LayoutInput, LayoutOutput, LayoutPartialTree, NodeId, TraversePartialTree,
};

use super::LayoutTree;
use crate::layout::{
    BoxId,
    style::{StyleView, decode, resolve_calc},
};

/// The children of a box, by taffy's ids.
pub(in crate::layout) struct ChildIter<'a>(std::slice::Iter<'a, BoxId>);

impl Iterator for ChildIter<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        self.0.next().map(|&id| id.into())
    }
}

impl TraversePartialTree for LayoutTree<'_> {
    type ChildIter<'b>
        = ChildIter<'b>
    where
        Self: 'b;

    fn child_ids(&self, parent: NodeId) -> ChildIter<'_> {
        ChildIter(self.boxes.get(parent.into()).children.iter())
    }

    fn child_count(&self, parent: NodeId) -> usize {
        self.boxes.get(parent.into()).children.len()
    }

    fn get_child_id(&self, parent: NodeId, index: usize) -> NodeId {
        self.boxes.get(parent.into()).children[index].into()
    }
}

impl LayoutPartialTree for LayoutTree<'_> {
    type CoreContainerStyle<'b>
        = StyleView<'b>
    where
        Self: 'b;

    type CustomIdent = String;

    fn get_core_container_style(&self, node: NodeId) -> StyleView<'_> {
        self.view(node)
    }

    fn resolve_calc_value(&self, value: *const (), basis: f32) -> f32 {
        match decode(value) {
            Some((id, slot)) if id.index() < self.boxes.boxes.len() => {
                resolve_calc(self.style(id), slot, basis)
            }
            _ => 0.0,
        }
    }

    fn set_unrounded_layout(&mut self, node: NodeId, layout: &taffy::Layout) {
        let id = BoxId::from(node);
        if std::mem::replace(&mut self.boxes.get_mut(id).layout, *layout) != *layout {
            self.boxes.changed.boxes.push(id);
        }
    }

    fn compute_child_layout(&mut self, node: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.compute_cached(node, inputs, None)
    }
}

impl LayoutBlockContainer for LayoutTree<'_> {
    type BlockContainerStyle<'b>
        = StyleView<'b>
    where
        Self: 'b;

    type BlockItemStyle<'b>
        = StyleView<'b>
    where
        Self: 'b;

    fn get_block_container_style(&self, node: NodeId) -> StyleView<'_> {
        self.view(node)
    }

    fn get_block_child_style(&self, child: NodeId) -> StyleView<'_> {
        self.view(child)
    }

    fn compute_block_child_layout(
        &mut self,
        node: NodeId,
        inputs: LayoutInput,
        block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        self.compute_cached(node, inputs, block_ctx)
    }
}

impl LayoutFlexboxContainer for LayoutTree<'_> {
    type FlexboxContainerStyle<'b>
        = StyleView<'b>
    where
        Self: 'b;

    type FlexboxItemStyle<'b>
        = StyleView<'b>
    where
        Self: 'b;

    fn get_flexbox_container_style(&self, node: NodeId) -> StyleView<'_> {
        self.view(node)
    }

    fn get_flexbox_child_style(&self, child: NodeId) -> StyleView<'_> {
        self.view(child)
    }
}

impl LayoutContainingBlock for LayoutTree<'_> {
    type OofItemStyle<'b>
        = StyleView<'b>
    where
        Self: 'b;

    fn get_oof_item_style(&self, node: NodeId) -> StyleView<'_> {
        self.view(node)
    }

    fn clear_hoisted_children(&mut self, node: NodeId) {
        self.boxes.get_mut(node.into()).hoisted.clear();
    }

    fn add_hoisted_children(&mut self, node: NodeId, hoisted: &[NodeId]) {
        let list = &mut self.boxes.get_mut(node.into()).hoisted;
        list.extend(hoisted.iter().map(|&id| BoxId::from(id)));
    }
}

impl CacheTree for LayoutTree<'_> {
    fn cache_get(&mut self, node: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        self.boxes.get_mut(node.into()).cache.get(inputs)
    }

    fn cache_store(&mut self, node: NodeId, inputs: &LayoutInput, output: LayoutOutput) {
        self.boxes.get_mut(node.into()).cache.store(inputs, output);
    }

    fn cache_clear(&mut self, node: NodeId) {
        self.boxes.get_mut(node.into()).cache.clear();
    }
}
