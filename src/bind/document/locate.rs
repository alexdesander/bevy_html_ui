//! Finds the bindings of an element between two updates, when an event
//! reaches it.

use std::collections::HashSet;

use super::{
    Bindings, Sources,
    definition::{BlockDef, DOCUMENT, TemplateDef},
    scope::{BindingScope, LoopFrame},
    state::{BlockState, CopyState},
};
use crate::{
    Dom, NodeId,
    bind::{Expression, Formatters, Value},
};

/// The block that an element is bound in, and the loops around it.
pub(super) struct Located<'a> {
    pub(super) block: &'a BlockDef,
    pub(super) state: &'a BlockState,
    /// The entries as the sources have them at the moment.
    pub(super) frames: Vec<LoopFrame<'a, 'a>>,
    /// The list of each loop in `frames`.
    pub(super) lists: Vec<&'a Expression>,
}

impl Bindings {
    /// Finds the block around `element` for which `declares` holds.
    pub(super) fn locate<'a>(
        &'a self,
        dom: &Dom,
        element: NodeId,
        sources: &'a dyn Sources,
        formatters: &Formatters,
        declares: impl Fn(&BlockDef, &BlockState) -> bool,
    ) -> Option<Located<'a>> {
        let ancestors: HashSet<NodeId> =
            std::iter::successors(Some(element), |&node| dom.parent(node)).collect();
        let mut block = &self.blocks[DOCUMENT];
        let mut state = &self.document;
        // From the document inward, always into the copy the element is in.
        let mut path = Vec::new();
        while !declares(block, state) {
            let step = copy_around(block, state, &ancestors)?;
            block = &self.blocks[step.template.block];
            state = &step.copy.block;
            path.push(step);
        }
        let mut located = Located {
            block,
            state,
            frames: Vec::new(),
            lists: Vec::new(),
        };
        // The lists are evaluated only for an element that was found, as
        // they can call formatters of the game.
        for step in path {
            self.push_frame(&mut located, &step, sources, formatters);
        }
        Some(located)
    }

    /// Adds the frame of the loop that `step` goes into, if it is one.
    fn push_frame<'a>(
        &'a self,
        located: &mut Located<'a>,
        step: &Step<'a>,
        sources: &'a dyn Sources,
        formatters: &Formatters,
    ) {
        let list = step.template.list.as_ref();
        let (Some(list), Some(names)) = (
            list.and_then(|list| list.expression.as_ref()),
            self.blocks[step.template.block].loops.last(),
        ) else {
            return;
        };
        let scope = BindingScope {
            sources,
            frames: &located.frames,
        };
        let value = list
            .evaluate(&scope, formatters, self.translator.as_deref())
            .ok()
            .and_then(|list| list.entry(step.position))
            .map_or(Value::Null, Value::from_reflect);
        located.frames.push(LoopFrame {
            names,
            value,
            position: step.position,
            changed: false,
        });
        located.lists.push(list);
    }
}

/// A step from a block into a copy of one of its templates.
struct Step<'a> {
    template: &'a TemplateDef,
    /// The number of the entry that the copy is for.
    position: usize,
    copy: &'a CopyState,
}

/// The copy in a block whose root is one of `ancestors`.
fn copy_around<'a>(
    block: &'a BlockDef,
    state: &'a BlockState,
    ancestors: &HashSet<NodeId>,
) -> Option<Step<'a>> {
    let mut templates = block.templates.iter().zip(&state.templates);
    templates.find_map(|(template, state)| {
        let mut entries = state.entries.iter().enumerate();
        entries.find_map(|(position, entry)| {
            let copy = entry.copy.as_ref()?;
            ancestors.contains(&copy.root).then_some(Step {
                template,
                position,
                copy,
            })
        })
    })
}
