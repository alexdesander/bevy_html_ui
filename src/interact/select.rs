//! Selects and their pickers, as Chromium's customizable select works.
//!
//! A press on a select, or Enter or Space on a focused one, opens its picker.
//! Focus moves to the selected option, or else to the first enabled one. The
//! focused option is the highlighted one. While the picker is open:
//!
//! | Input | What it does |
//! | --- | --- |
//! | ArrowUp, ArrowDown | highlights the previous or next enabled option |
//! | Enter, Space, a click on an option | picks the option |
//! | Escape, Tab, a press on the select | closes the picker |
//! | a press elsewhere, focus that moves elsewhere | closes the picker without focusing the select |
//! | a press on a disabled option | focuses the select, and the picker stays open |
//!
//! Picking another option than the selected one sends `input` and `change` at
//! the select. Unless the table says otherwise, focus goes back to the select.
//!
//! Some rules are not Chromium's:
//!
//! - `Nav::Left` and `Nav::Right` on a focused closed select pick the previous
//!   or next enabled option. `Nav::Up` and `Nav::Down` move focus.
//! - In an open picker, the navigation actions do what their keys do.
//!   `Nav::ActivateRelease` picks or opens.

use super::{
    Context, EventInfo, EventKind, EventSource, Interaction, Key, KeyInput, Nav, ScrollBehavior,
    keyboard::key_info, navigate::Step,
};
use crate::{ControlKind, Document, ElementState, NodeId};

/// Input to selects.
impl Document {
    /// A press of the primary button on `target`. It opens the picker of a
    /// closed select and returns the option to focus, or closes an open picker.
    pub(super) fn press_select(
        &mut self,
        state: &mut Interaction,
        target: NodeId,
        info: &EventInfo,
        context: &Context,
    ) -> Option<NodeId> {
        if let Some(select) = self.dom().open_select() {
            if target == select {
                self.close_picker(state, info, context);
            } else if self.option_around(select, target).is_none() {
                self.dom_mut().set_open(select, false);
            }
            return None;
        }
        let select = self
            .chain(Some(target))
            .into_iter()
            .find(|&node| self.dom().control_kind(node) == Some(ControlKind::Select))
            .filter(|&node| self.is_select(node))?;
        // Recorded from Chromium: the option shows focus if the select showed
        // it.
        let visible = self
            .dom()
            .state(select)
            .contains(ElementState::FOCUS_VISIBLE);
        self.open_picker(state, select, visible, info, context)
    }

    /// Picks the enabled option of the open picker that `target` is in, before
    /// the click on it is dispatched. Returns whether there is one.
    pub(super) fn click_option(
        &mut self,
        state: &mut Interaction,
        target: NodeId,
        info: &EventInfo,
        context: &Context,
    ) -> bool {
        let Some(select) = self.dom().open_select() else {
            return false;
        };
        let option = self.option_around(select, target);
        let Some(option) = option.filter(|&option| !self.disabled(option)) else {
            return false;
        };
        self.pick_option(state, option, info, context);
        true
    }

    /// Lets a select or the open picker take `key`, after its `keydown` or
    /// `keyup`. Returns whether it did.
    pub(super) fn select_key(
        &mut self,
        state: &mut Interaction,
        focused: Option<NodeId>,
        key: &KeyInput,
        context: &Context,
    ) -> bool {
        if key.modifiers.makes_shortcut() {
            return false;
        }
        let activates = matches!(key.key, Key::Enter | Key::Space);
        if !key.pressed {
            // The press opened or picked already. The release must not make a
            // navigation action.
            return activates
                && focused.is_some_and(|node| {
                    self.is_select(node) || self.dom().open_select_of(node).is_some()
                });
        }
        if self.picker_has_focus(state, focused) {
            match key.key {
                Key::ArrowUp => self.step_highlight(state, Step::Previous, context),
                Key::ArrowDown => self.step_highlight(state, Step::Next, context),
                Key::Enter | Key::Space => {
                    let info = key_info(state, key);
                    self.pick_highlighted(state, &info, context);
                }
                Key::Escape | Key::Tab => {
                    let info = key_info(state, key);
                    self.close_picker(state, &info, context);
                }
                _ => return false,
            }
            return true;
        }
        match focused {
            Some(node) if activates && !key.repeat && self.is_select(node) => {
                let info = key_info(state, key);
                self.open_picker(state, node, true, &info, context);
                true
            }
            _ => false,
        }
    }

    /// Lets a select or the open picker take the navigation action `nav`.
    /// Returns whether it did.
    pub(super) fn select_nav(
        &mut self,
        state: &mut Interaction,
        focused: Option<NodeId>,
        nav: Nav,
        context: &Context,
    ) -> bool {
        let info = EventInfo::without_pointer(state, EventSource::Navigation);
        if self.picker_has_focus(state, focused) {
            match nav {
                Nav::Up => self.step_highlight(state, Step::Previous, context),
                Nav::Down => self.step_highlight(state, Step::Next, context),
                Nav::ActivatePress | Nav::Left | Nav::Right => {}
                Nav::ActivateRelease => self.pick_highlighted(state, &info, context),
                Nav::Cancel | Nav::Next | Nav::Previous => {
                    self.close_picker(state, &info, context);
                }
            }
            return true;
        }
        let Some(node) = focused.filter(|&node| self.is_select(node)) else {
            return false;
        };
        match nav {
            Nav::Left => self.step_select(state, node, Step::Previous, &info, context),
            Nav::Right => self.step_select(state, node, Step::Next, &info, context),
            // The release opens the picker.
            Nav::ActivatePress => {}
            Nav::ActivateRelease => {
                self.open_picker(state, node, true, &info, context);
            }
            _ => return false,
        }
        true
    }
}

/// The picker.
impl Document {
    /// Opens the picker of `select`, closes any other, and focuses an option,
    /// which is returned. `:focus-visible` matches it if `visible`.
    fn open_picker(
        &mut self,
        state: &mut Interaction,
        select: NodeId,
        visible: bool,
        info: &EventInfo,
        context: &Context,
    ) -> Option<NodeId> {
        if let Some(other) = self.dom().open_select() {
            self.dom_mut().set_open(other, false);
        }
        self.dom_mut().set_open(select, true);
        let dom = self.dom();
        let option = dom
            .selected_option(select)
            .filter(|&option| self.is_enabled_option(option))
            .or_else(|| {
                dom.options(select)
                    .find(|&option| self.is_enabled_option(option))
            })?;
        state.focus.from_pointer = !visible;
        self.focus_and_dispatch(state, Some(option), visible, info, context);
        Some(option)
    }

    /// Closes the open picker. Focus goes from its option back to the select,
    /// and is visible there if it was on the option.
    fn close_picker(&mut self, state: &mut Interaction, info: &EventInfo, context: &Context) {
        let Some(select) = self.dom().open_select() else {
            return;
        };
        let highlighted = self.highlighted(state);
        self.dom_mut().set_open(select, false);
        if let Some(option) = highlighted {
            let flags = self.dom().state(option);
            let visible = flags.contains(ElementState::FOCUS_VISIBLE);
            state.focus.from_pointer = !visible;
            self.focus_and_dispatch(state, Some(select), visible, info, context);
        }
    }

    /// Closes the open picker if focus moved away from its select and options.
    pub(super) fn close_picker_without_focus(&mut self, state: &Interaction) {
        let focused = state.focus.node;
        if let Some(select) = self.dom().open_select()
            && !self.picker_has_focus(state, focused)
        {
            self.dom_mut().set_open(select, false);
        }
    }

    /// Whether a picker is open and `focused` is its select or an option of it.
    fn picker_has_focus(&self, state: &Interaction, focused: Option<NodeId>) -> bool {
        let open = self.dom().open_select();
        open.is_some() && (focused == open || self.highlighted(state).is_some())
    }

    /// The option of the open picker that has focus.
    fn highlighted(&self, state: &Interaction) -> Option<NodeId> {
        let dom = self.dom();
        let select = dom.open_select()?;
        self.focused_in_tree(state)
            .filter(|&node| dom.parent(node) == Some(select))
    }

    /// Highlights the enabled option beside the highlighted one, if there is
    /// one.
    fn step_highlight(&mut self, state: &mut Interaction, step: Step, context: &Context) {
        let Some(select) = self.dom().open_select() else {
            return;
        };
        let highlighted = self.highlighted(state);
        if let Some((_, option)) = self.neighbor_option(select, highlighted, step) {
            self.focus_by_navigation(state, option, context);
        }
    }

    /// Picks the highlighted option. Without one, the picker closes.
    fn pick_highlighted(&mut self, state: &mut Interaction, info: &EventInfo, context: &Context) {
        match self.highlighted(state) {
            Some(option) => self.pick_option(state, option, info, context),
            None => self.close_picker(state, info, context),
        }
    }

    /// Selects `option` of the open picker, and closes the picker.
    fn pick_option(
        &mut self,
        state: &mut Interaction,
        option: NodeId,
        info: &EventInfo,
        context: &Context,
    ) {
        let Some(select) = self.dom().open_select() else {
            return;
        };
        if self.dom().selected_option(select) != Some(option) {
            let index = self.dom().options(select).position(|node| node == option);
            self.select_index(state, select, index, info, context);
        }
        self.close_picker(state, info, context);
    }

    /// Scrolls the open picker to show `option`, as focus in Chromium does. An
    /// option that is partly in view comes in fully, by as little as possible.
    /// One that is out of view goes to the middle.
    pub(crate) fn reveal_option(&mut self, option: NodeId) {
        let Some(select) = self.dom().open_select_of(option) else {
            return;
        };
        let (Some(rect), Some(port), Some((_, scrolled))) = (
            self.border_box(option),
            self.scrollport(select),
            self.scroll_offset(select),
        ) else {
            return;
        };
        let (top, bottom) = (port.y + scrolled, port.y + scrolled + port.height);
        let end = rect.y + rect.height;
        let y = if rect.y >= top && end <= bottom {
            return;
        } else if end <= top || rect.y >= bottom {
            rect.y + rect.height / 2.0 - port.y - port.height / 2.0
        } else if rect.y < top {
            rect.y - port.y
        } else {
            end - port.y - port.height
        };
        self.scroll_to_with(select, f32::NAN, y, ScrollBehavior::Instant);
    }
}

/// Options.
impl Document {
    /// Whether `node` is a select that can open its picker. One that left the
    /// document can still be hit until the next update, but cannot open.
    fn is_select(&self, node: NodeId) -> bool {
        self.dom().control_kind(node) == Some(ControlKind::Select)
            && !self.disabled(node)
            && self.dom().is_connected(node)
    }

    fn is_enabled_option(&self, option: NodeId) -> bool {
        !self.dom().state(option).contains(ElementState::DISABLED)
    }

    /// The child of `select` that is `node` or around it.
    fn option_around(&self, select: NodeId, node: NodeId) -> Option<NodeId> {
        self.chain(Some(node))
            .into_iter()
            .find(|&node| self.dom().parent(node) == Some(select))
    }

    /// The nearest enabled option of `select` before or after `from`, with its
    /// index. Without `from`, it is the first enabled one.
    fn neighbor_option(
        &self,
        select: NodeId,
        from: Option<NodeId>,
        step: Step,
    ) -> Option<(usize, NodeId)> {
        let options: Vec<NodeId> = self.dom().options(select).collect();
        let at = from.and_then(|from| options.iter().position(|&option| option == from));
        let enabled = |index: &usize| self.is_enabled_option(options[*index]);
        let found = match (at, step) {
            (Some(at), Step::Next) => (at + 1..options.len()).find(enabled),
            (Some(at), Step::Previous) => (0..at).rfind(enabled),
            (None, _) => (0..options.len()).find(enabled),
        };
        found.map(|index| (index, options[index]))
    }

    /// Selects the enabled option beside the selected one of the closed
    /// `select`, if there is one.
    fn step_select(
        &mut self,
        state: &mut Interaction,
        select: NodeId,
        step: Step,
        info: &EventInfo,
        context: &Context,
    ) {
        let selected = self.dom().selected_option(select);
        if let Some((index, _)) = self.neighbor_option(select, selected, step) {
            self.select_index(state, select, Some(index), info, context);
        }
    }

    /// Selects the option at `index` as the user does, with `input` and
    /// `change`.
    fn select_index(
        &mut self,
        state: &mut Interaction,
        select: NodeId,
        index: Option<usize>,
        info: &EventInfo,
        context: &Context,
    ) {
        self.dom_mut().set_selected_index(select, index);
        self.dispatch(state, EventKind::Input, select, info.clone(), context);
        self.dispatch(state, EventKind::Change, select, info.clone(), context);
    }
}
