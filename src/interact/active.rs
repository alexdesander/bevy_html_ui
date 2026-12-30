//! `:active`: the elements under a press until its release, wherever the
//! pointer goes meanwhile. As in Chromium, any button makes them active.

use std::collections::HashSet;

use super::{Interaction, state::MovesSeen};
use crate::{Document, ElementState, NodeId};

impl Document {
    /// Moves `:active` to the elements of `chain` and the controls of the
    /// labels among them.
    pub(super) fn set_active(&mut self, state: &mut Interaction, chain: Vec<NodeId>) {
        let chain = self.with_labeled(chain);
        self.move_flag(ElementState::ACTIVE, &state.active.chain, &chain);
        state.active.chain = chain;
    }

    /// Ends the press or the activation that set `:active`.
    pub(super) fn end_active(&mut self, state: &mut Interaction) {
        self.set_active(state, Vec::new());
        state.active.button = None;
        state.active.follows_hover = false;
        state.active.activated = None;
        state.pointer.press = None;
    }

    /// Ends `:active`, the press and the activation on elements that left the
    /// tree since the last call, also if they were put back. Their release then
    /// clicks nothing, as in Chromium.
    ///
    /// This runs before each input and each update, so that it sees every move
    /// between a press and its release.
    pub(crate) fn drop_detached_active(&mut self) {
        let dom = self.dom();
        let moves = MovesSeen {
            listed: dom.moved().len(),
            count: dom.moves(),
        };
        let state = self.interaction_mut();
        let seen = std::mem::replace(&mut state.active.moves_seen, moves);
        if state.active.chain.is_empty()
            && state.active.activated.is_none()
            && state.pointer.press.is_none()
        {
            return;
        }
        self.with_interaction(|document, state| document.drop_detached_since(state, seen));
    }

    /// [`drop_detached_active`](Self::drop_detached_active) for the moves after
    /// `seen`.
    fn drop_detached_since(&mut self, state: &mut Interaction, seen: MovesSeen) {
        let dom = self.dom();
        let moved: HashSet<NodeId> = dom
            .moved()
            .get(seen.listed..)
            .unwrap_or_default()
            .iter()
            .copied()
            .collect();
        // Past a limit, the tree does not list its moves. Any move then counts
        // as one of every pressed element.
        let any_moved = dom.unlisted() && dom.moves() != seen.count;
        let left_tree = |node: NodeId| {
            !dom.is_connected(node)
                || any_moved
                || self.chain(Some(node)).iter().any(|up| moved.contains(up))
        };
        if state
            .pointer
            .press
            .is_some_and(|press| left_tree(press.target))
        {
            state.pointer.press = None;
        }
        if state.active.activated.is_some_and(left_tree) {
            state.active.activated = None;
        }
        let (detached, kept): (Vec<NodeId>, Vec<NodeId>) = state
            .active
            .chain
            .iter()
            .partition(|&&node| left_tree(node));
        // Recorded from Chromium: the `:active` of a pointer then goes to what
        // is hovered.
        if state.active.button.is_some() && !detached.is_empty() {
            state.active.follows_hover = true;
        }
        for node in detached {
            let _ = self.dom_mut().set_state(node, ElementState::ACTIVE, false);
        }
        state.active.chain = kept;
    }
}
