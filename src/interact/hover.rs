//! `:hover` and the boundary events of the pointer.
//!
//! A pointer that comes onto another element sends, as in Chromium:
//!
//! 1. `pointerout` to the old target
//! 2. `pointerleave` to each element it left, the innermost first
//! 3. `pointerover` to the new target
//! 4. `pointerenter` to each element it entered, the outermost first
//!
//! `:hover` matches the element under the pointer and its ancestors, and the
//! controls of the labels among them.

use super::{Context, EventInfo, EventKind, EventSource, Interaction};
use crate::{ControlKind, Document, ElementState, NodeId};

impl Document {
    /// Finds what is under the pointer again, after the document changed. While
    /// a scrollbar or a slider is held, hover stays.
    pub(super) fn recompute_hover(&mut self, state: &mut Interaction, context: &Context) {
        let Some((x, y)) = state.pointer.position else {
            return;
        };
        if state.scrollbar.press.is_some() || state.slider.press.is_some() {
            return;
        }
        let hit = self.hit_test(x, y);
        if self.has_pointer(state, hit) {
            self.move_hover(state, hit, context);
            self.sync_parts(state);
        } else {
            self.leave(state, context);
        }
    }

    /// Ends hover as the pointer leaves the document.
    pub(super) fn leave(&mut self, state: &mut Interaction, context: &Context) {
        self.move_hover(state, None, context);
        state.pointer.position = None;
        self.sync_parts(state);
    }

    /// Moves hover to `hit` and its ancestors, with the boundary events.
    pub(super) fn move_hover(
        &mut self,
        state: &mut Interaction,
        hit: Option<NodeId>,
        context: &Context,
    ) {
        let new = self.chain(hit);
        if std::mem::take(&mut state.active.follows_hover) {
            self.set_active(state, new.clone());
        }
        if new == state.hover.chain {
            if state.hover.relabel || state.hover.open_select != self.dom().open_select() {
                self.set_hover_flags(state);
            }
            return;
        }
        let old = std::mem::take(&mut state.hover.chain);
        // The target can also stay while its ancestors change, after a move in
        // the tree. This sends no events.
        if old.first() != new.first() {
            self.send_boundary_events(state, &old, &new, context);
        }
        state.hover.chain = new;
        self.set_hover_flags(state);
    }

    /// Sends the events of a pointer that left the target `old[0]` for
    /// `new[0]`. Each target is followed by its ancestors.
    fn send_boundary_events(
        &mut self,
        state: &mut Interaction,
        old: &[NodeId],
        new: &[NodeId],
        context: &Context,
    ) {
        let (x, y) = state.pointer.position.unwrap_or_default();
        let info = EventInfo {
            x,
            y,
            ..EventInfo::without_pointer(state, EventSource::Pointer)
        };
        // Elements that were removed get no events.
        if let Some(&target) = old.first()
            && self.dom().contains(target)
        {
            self.dispatch(state, EventKind::PointerOut, target, info.clone(), context);
        }
        for &node in old {
            if !new.contains(&node) && self.dom().contains(node) {
                self.dispatch(state, EventKind::PointerLeave, node, info.clone(), context);
            }
        }
        if let Some(&target) = new.first() {
            self.dispatch(state, EventKind::PointerOver, target, info.clone(), context);
        }
        for &node in new.iter().rev() {
            if !old.contains(&node) {
                self.dispatch(state, EventKind::PointerEnter, node, info.clone(), context);
            }
        }
    }

    /// Sets the `HOVER` flag on the hovered elements and the controls of the
    /// labels among them, and clears it elsewhere.
    fn set_hover_flags(&mut self, state: &mut Interaction) {
        state.hover.relabel = false;
        state.hover.open_select = self.dom().open_select();
        let dom = self.dom();
        let chain = &state.hover.chain;
        // Recorded from Chromium: an open picker is in the top layer, so only
        // the option and what is inside it match `:hover`.
        let option = chain.iter().position(|&node| {
            dom.control_kind(node) == Some(ControlKind::Option)
                && dom.open_select_of(node).is_some()
        });
        let flagged = match option {
            Some(option) => chain[..=option].to_vec(),
            None => self.with_labeled(chain.clone()),
        };
        if flagged == state.hover.flagged {
            return;
        }
        self.move_flag(ElementState::HOVER, &state.hover.flagged, &flagged);
        state.hover.flagged = flagged;
    }

    /// Clears `flag` on the elements that are only in `old`, and sets it on
    /// those in `new`.
    pub(super) fn move_flag(&mut self, flag: ElementState, old: &[NodeId], new: &[NodeId]) {
        for &node in old {
            if !new.contains(&node) {
                // A removed element has no flags to clear.
                let _ = self.dom_mut().set_state(node, flag, false);
            }
        }
        for &node in new {
            let _ = self.dom_mut().set_state(node, flag, true);
        }
    }
}
