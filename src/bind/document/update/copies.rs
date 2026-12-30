//! Makes the copies of a template and finds where they go.
//!
//! No node marks the place of a template. Its copies go before its next
//! sibling that is no template, or last in the parent. If several templates
//! share that place, the copies of an earlier one go before those of a later
//! one.

use super::Update;
use crate::{
    Dom, DomError, NodeId,
    bind::document::{
        definition::{BlockDef, PrototypeData, TemplateDef},
        state::{BlockState, CopyState, EntryState},
    },
};

/// Finds the node that the new copies of a template go before.
///
/// Both answers are kept, so that placing n copies takes O(n).
#[derive(Default)]
pub(super) struct CopyPlaces {
    next_copy: NextCopy,
    /// The node after all copies of the template, once it was asked for.
    /// `Some(None)` if they are last in the parent.
    after_all: Option<Option<NodeId>>,
}

/// The first copy after the current entry.
#[derive(Default)]
enum NextCopy {
    #[default]
    Unknown,
    /// The copy of the entry `position`.
    At {
        position: usize,
        root: NodeId,
    },
    None,
}

impl CopyPlaces {
    /// The node that a new copy for the entry `position` goes before. `None`
    /// if it goes last. `after_all` finds the node after all copies.
    pub(super) fn before(
        &mut self,
        entries: &[EntryState],
        position: usize,
        after_all: impl FnOnce() -> Option<NodeId>,
    ) -> Option<NodeId> {
        let is_known = match self.next_copy {
            NextCopy::Unknown => false,
            NextCopy::At { position: next, .. } => next > position,
            NextCopy::None => true,
        };
        if !is_known {
            let mut later = entries.iter().enumerate().skip(position + 1);
            self.next_copy = later
                .find_map(|(position, entry)| {
                    let root = entry.copy.as_ref()?.root;
                    Some(NextCopy::At { position, root })
                })
                .unwrap_or(NextCopy::None);
        }
        match self.next_copy {
            NextCopy::At { root, .. } => Some(root),
            _ => *self.after_all.get_or_insert_with(after_all),
        }
    }
}

/// The node after all copies of the template `index` of a block. `None` if
/// they are last in their parent.
pub(super) fn node_after_copies(
    dom: &Dom,
    block: &BlockDef,
    state: &BlockState,
    index: usize,
) -> Option<NodeId> {
    let template = &block.templates[index];
    let parent = state.nodes[template.parent];
    // The game can have moved a node away.
    let is_in_place = |node: &NodeId| dom.parent(*node) == Some(parent);
    let next_templates = block.templates[index + 1..]
        .iter()
        .zip(&state.templates[index + 1..])
        .take_while(|(next, _)| (next.parent, next.next) == (template.parent, template.next));
    next_templates
        .flat_map(|(_, next)| &next.entries)
        .filter_map(|entry| entry.copy.as_ref().map(|copy| copy.root))
        .find(is_in_place)
        .or_else(|| {
            template
                .next
                .map(|next| state.nodes[next])
                .filter(is_in_place)
        })
}

impl Update<'_, '_> {
    /// Makes a copy of `template` in `parent`, before `before` or last. If it
    /// fails, nothing is left of the copy.
    pub(super) fn copy(
        &mut self,
        template: &TemplateDef,
        parent: NodeId,
        before: Option<NodeId>,
    ) -> Result<CopyState, DomError> {
        let mut nodes = Vec::with_capacity(template.prototype.len());
        let inserted = create_nodes(self.dom, template, &mut nodes)
            .and_then(|()| self.dom.insert_before(parent, nodes[0], before));
        if let Err(error) = inserted {
            // The last node may not be attached to the first one yet.
            for node in nodes.first().into_iter().chain(nodes.last()) {
                self.dom.remove(*node);
            }
            return Err(error);
        }
        let root = nodes[0];
        let block = BlockState::new(&self.blocks[template.block], nodes, |nodes, node| {
            Some(match template.prototype[node].parent {
                Some(index) => nodes[index],
                None => parent,
            })
        });
        Ok(CopyState { root, block })
    }
}

/// Creates the nodes of a copy of `template` and appends them to `nodes`,
/// one for each node of the prototype. The first one is the root, which is
/// not in the tree yet.
fn create_nodes(
    dom: &mut Dom,
    template: &TemplateDef,
    nodes: &mut Vec<NodeId>,
) -> Result<(), DomError> {
    let mut skip_to = 0;
    for (index, prototype) in template.prototype.iter().enumerate() {
        if prototype.is_template {
            skip_to = skip_to.max(prototype.end);
        }
        if index < skip_to {
            // Keeps the indices right. The inner template has nodes of its
            // own, so nobody reads this one.
            nodes.push(nodes[0]);
            continue;
        }
        match &prototype.data {
            PrototypeData::Element { tag, attributes } => {
                let node = dom.create_element(tag)?;
                nodes.push(node);
                for (name, value) in attributes {
                    dom.set_attribute(node, name, value)?;
                }
            }
            PrototypeData::Text(text) => nodes.push(dom.create_text(text)?),
        }
        if let Some(parent) = prototype.parent {
            dom.append_child(nodes[parent], nodes[index])?;
        }
    }
    Ok(())
}
