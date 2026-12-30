//! What the navigation actions do.
//!
//! An open or closed select takes the actions it uses first, as `select` says.
//! Otherwise:
//!
//! | Action | What it does |
//! | --- | --- |
//! | `Next`, `Previous` | moves focus in Tab order |
//! | `Left`, `Right` | on a radio: checks the previous or next one of its group |
//! | | in a text field: moves the caret |
//! | | on a range slider: steps it |
//! | | elsewhere: moves focus in that direction |
//! | `Up`, `Down` | moves focus in that direction |
//! | `ActivatePress`, `ActivateRelease` | presses and clicks the focused element |
//! | `Cancel` | sends `cancel` |
//!
//! What `Left` and `Right` do on a radio and a slider is a rule of this UI, not
//! of Chromium.

use super::{Context, EventInfo, EventKind, EventSource, Interaction, Nav};
use crate::{ControlKind, Document, NodeId};

/// Which neighbor of an element, an option or a value to go to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Previous,
    Next,
}

impl Document {
    pub(super) fn navigate(&mut self, state: &mut Interaction, nav: Nav, context: &Context) {
        if matches!(nav, Nav::Left | Nav::Right) {
            self.end_composition(state, Some(context));
        }
        let focused = self.focused_in_tree(state);
        if self.select_nav(state, focused, nav, context) {
            return;
        }
        match nav {
            Nav::Next => self.focus_in_tab_order(state, focused, Step::Next, context),
            Nav::Previous => self.focus_in_tab_order(state, focused, Step::Previous, context),
            Nav::Left => self.step_or_move(state, focused, Step::Previous, context),
            Nav::Right => self.step_or_move(state, focused, Step::Next, context),
            Nav::Up | Nav::Down => self.focus_in_direction(state, focused, nav, context),
            Nav::ActivatePress => self.activate_press(state, focused),
            Nav::ActivateRelease => self.activate_release(state, focused, context),
            Nav::Cancel => {
                if let Some(target) = self.key_target(state) {
                    let info = EventInfo::without_pointer(state, EventSource::Navigation);
                    self.dispatch(state, EventKind::Cancel, target, info, context);
                }
            }
        }
    }

    /// Does `Nav::Left` for `Step::Previous`, and `Nav::Right` for
    /// `Step::Next`.
    fn step_or_move(
        &mut self,
        state: &mut Interaction,
        focused: Option<NodeId>,
        step: Step,
        context: &Context,
    ) {
        match focused {
            Some(node) if self.dom().control_kind(node) == Some(ControlKind::Radio) => {
                self.step_radio(state, node, step, context);
            }
            Some(_) if self.step_caret(state, step) => {}
            Some(node) if self.is_slider(node) => self.step_slider(state, node, step, context),
            _ => {
                let direction = match step {
                    Step::Previous => Nav::Left,
                    Step::Next => Nav::Right,
                };
                self.focus_in_direction(state, focused, direction, context);
            }
        }
    }

    /// Focuses and clicks the neighbor of the radio `from` in its group,
    /// wrapping around. Radios that cannot take focus are skipped.
    fn step_radio(&mut self, state: &mut Interaction, from: NodeId, step: Step, context: &Context) {
        let group: Vec<NodeId> = self
            .dom()
            .radio_group(from)
            .into_iter()
            .filter(|&node| node == from || self.is_focusable(node))
            .collect();
        let Some(at) = group.iter().position(|&node| node == from) else {
            return;
        };
        if group.len() < 2 {
            return;
        }
        let distance = match step {
            Step::Previous => group.len() - 1,
            Step::Next => 1,
        };
        let radio = group[(at + distance) % group.len()];
        self.focus_by_navigation(state, radio, context);
        let info = EventInfo::without_pointer(state, EventSource::Navigation);
        self.click(state, radio, info, context);
    }

    fn activate_press(&mut self, state: &mut Interaction, focused: Option<NodeId>) {
        let Some(node) = focused.filter(|&node| !self.disabled(node)) else {
            return;
        };
        state.active.activated = Some(node);
        // Recorded from Chromium: a key makes only the element `:active`, not
        // its ancestors.
        if state.active.chain.is_empty() {
            self.set_active(state, vec![node]);
        }
    }

    fn activate_release(
        &mut self,
        state: &mut Interaction,
        focused: Option<NodeId>,
        context: &Context,
    ) {
        let Some(node) = state.active.activated.take() else {
            return;
        };
        if state.active.button.is_none() {
            self.set_active(state, Vec::new());
        }
        if focused == Some(node) && !self.disabled(node) {
            let info = EventInfo::without_pointer(state, EventSource::Navigation);
            self.click(state, node, info, context);
        }
    }

    /// Focuses `node` for a key or a navigation action, and scrolls it into
    /// view. Focus from the pointer or from Rust does not scroll.
    pub(super) fn focus_by_navigation(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        context: &Context,
    ) {
        state.focus.from_pointer = false;
        let events = self.move_focus(state, Some(node), true, Some(context));
        // Tab order can wrap around to a field that is composing.
        if !self.composing(node) {
            self.field_reached_by_navigation(state, node);
        }
        let info = EventInfo::without_pointer(state, EventSource::Navigation);
        self.dispatch_all(state, events, &info, context);
        if self.dom().open_select_of(node).is_some() {
            // A picker is in the top layer, so nothing but itself scrolls its
            // options.
            self.reveal_option(node);
        } else {
            self.scroll_into_view_with(node, self.user_scroll());
        }
    }
}
