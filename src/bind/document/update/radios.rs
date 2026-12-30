//! Settles which radio of a group is checked.

use crate::{
    Dom,
    bind::{
        document::{
            definition::{BlockDef, RadioDef},
            state::BlockState,
        },
        write::control,
    },
};

/// Shows the last values of all radios of a block again, in document order.
///
/// If the data checks several radios of a group, the last one wins. A radio
/// that did not change would not win against one that did, and a radio that
/// was removed takes the check with it. So every radio takes its turn at
/// every update.
pub(super) fn show_again(dom: &mut Dom, blocks: &[BlockDef], block: usize, state: &BlockState) {
    let def = &blocks[block];
    for radio in &def.radios {
        match *radio {
            RadioDef::Radio { target, binding } => {
                let target_state = &state.targets[target];
                let node = state.nodes[def.targets[target].node];
                if !target_state.ended
                    && dom.parent(node) == target_state.parent
                    && let Some(shown) = &target_state.bindings[binding].shown
                {
                    control::show_radio(dom, node, shown.as_deref());
                }
            }
            RadioDef::Template(template) => {
                let inner = def.templates[template].block;
                for entry in &state.templates[template].entries {
                    if let Some(copy) = &entry.copy {
                        show_again(dom, blocks, inner, &copy.block);
                    }
                }
            }
        }
    }
}
