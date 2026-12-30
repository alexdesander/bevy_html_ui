//! Selects: their options, the selected one, and whether the picker is open.

use super::ControlKind;
use crate::{Dom, ElementState, NodeId, dom::collapse_whitespace};

/// The options of a select.
impl Dom {
    /// The options of a select: its `option` children.
    pub(crate) fn options(&self, select: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.children(select)
            .filter(|&child| self.control_kind(child) == Some(ControlKind::Option))
    }

    /// The select that the option `option` belongs to.
    pub(super) fn select_of(&self, option: NodeId) -> Option<NodeId> {
        self.parent(option)
            .filter(|&parent| self.control_kind(parent) == Some(ControlKind::Select))
    }

    /// The value of an option: its `value` attribute, else its text.
    pub(super) fn option_value(&self, option: NodeId) -> String {
        match self.attribute(option, "value") {
            Some(value) => value.to_owned(),
            None => collapse_whitespace(&self.text_content(option)),
        }
    }

    /// The text that shows for an option: its `label` attribute unless that
    /// is empty, else its text.
    pub(super) fn option_label(&self, option: NodeId) -> String {
        match self.attribute(option, "label") {
            Some(label) if !label.is_empty() => label.to_owned(),
            _ => collapse_whitespace(&self.text_content(option)),
        }
    }
}

/// The selected option.
impl Dom {
    /// The index of a select's selected option among its options. `None` if
    /// none is selected, and for anything but a select.
    pub fn selected_index(&self, node: NodeId) -> Option<usize> {
        let selected = self.selected_option(node)?;
        self.options(node).position(|option| option == selected)
    }

    /// Selects the option at `index` of a select's options, as setting
    /// HTML's `selectedIndex` does. `None`, and an index past the last
    /// option, leave none selected.
    ///
    /// Fires no event. Returns false, and changes nothing, for anything but a
    /// select.
    pub fn set_selected_index(&mut self, node: NodeId, index: Option<usize>) -> bool {
        if self.control_kind(node) != Some(ControlKind::Select) {
            return false;
        }
        self.select_option(node, index);
        true
    }

    /// A select's selected option.
    pub(crate) fn selected_option(&self, select: NodeId) -> Option<NodeId> {
        let control = self.control(select)?;
        if control.kind != ControlKind::Select {
            return None;
        }
        control
            .selected_option
            .and_then(|index| self.live_id(index))
            .filter(|&option| self.parent(option) == Some(select))
    }

    /// Selects the option at `index` of a select and unselects the others.
    /// The chosen one is dirty from then on, so its `selected` attribute does
    /// not change it any more.
    pub(super) fn select_option(&mut self, select: NodeId, index: Option<usize>) {
        let options: Vec<NodeId> = self.options(select).collect();
        let chosen = index.and_then(|index| options.get(index).copied());
        for option in options {
            let is_chosen = Some(option) == chosen;
            if let Some(control) = self.control_mut(option) {
                control.selected_dirty |= is_chosen;
            }
            self.set_selectedness(option, is_chosen);
        }
        self.set_selected_of(select, chosen);
    }

    /// Runs HTML's selectedness setting algorithm on a select: of several
    /// selected options the last one stays selected, and with none the first
    /// one that is not disabled becomes selected.
    ///
    /// `leaving` is an option that is about to be removed and does not
    /// count.
    pub(super) fn reset_select(&mut self, select: NodeId, leaving: Option<NodeId>) {
        let options: Vec<NodeId> = self
            .options(select)
            .filter(|&option| Some(option) != leaving)
            .collect();
        let is_selected =
            |option: NodeId| self.control(option).is_some_and(|control| control.selected);
        let is_enabled = |option: NodeId| self.attribute(option, "disabled").is_none();
        let last_selected = options.iter().rev().find(|&&option| is_selected(option));
        let chosen = last_selected
            .or_else(|| options.iter().find(|&&option| is_enabled(option)))
            .copied();
        for option in options {
            self.set_selectedness(option, Some(option) == chosen);
        }
        self.set_selected_of(select, chosen);
    }

    /// Records which option of a select is selected, and marks what the
    /// select shows.
    fn set_selected_of(&mut self, select: NodeId, option: Option<NodeId>) {
        let Some(control) = self.control_mut(select) else {
            return;
        };
        let index = option.map(|option| option.index() as u32);
        if control.selected_option != index {
            control.selected_option = index;
            self.control_changed(select);
        }
    }

    /// Sets whether an option is selected, and updates its flags.
    fn set_selectedness(&mut self, option: NodeId, on: bool) {
        let Some(control) = self.control_mut(option) else {
            return;
        };
        if control.selected != on {
            control.selected = on;
            self.sync_flags(option);
        }
    }

    /// Whether the select has recorded `option` as its selected one. Unlike
    /// [`selected_option`](Self::selected_option), this also holds for an
    /// option that was just taken out of the select.
    fn is_recorded_as_selected(&self, select: NodeId, option: NodeId) -> bool {
        self.control(select)
            .and_then(|control| control.selected_option)
            == Some(option.index() as u32)
    }
}

/// What changes of the tree do to a select.
impl Dom {
    /// Follows a change of the `selected` attribute of an option that is not
    /// dirty. An option that becomes selected unselects the others of its
    /// select. A select left without a selected option picks another.
    pub(super) fn option_selected(&mut self, option: NodeId, on: bool) {
        self.set_selectedness(option, on);
        let Some(select) = self.select_of(option) else {
            return;
        };
        if on {
            let old = self.selected_option(select);
            if let Some(old) = old.filter(|&old| old != option) {
                self.set_selectedness(old, false);
            }
            self.set_selected_of(select, Some(option));
        } else if self.selected_option(select) == Some(option) {
            self.reset_select(select, None);
        }
    }

    /// Follows a change of the `disabled` attribute of an option.
    pub(super) fn option_disabled(&mut self, option: NodeId) {
        self.control_changed(option);
        if let Some(select) = self.select_of(option) {
            if self.selected_option(select).is_none() {
                self.reset_select(select, None);
            }
            self.control_changed(select);
        }
    }

    /// Runs HTML's steps for an option that was inserted into a select.
    pub(super) fn option_inserted(&mut self, select: NodeId, option: NodeId) {
        let selected = self.control(option).is_some_and(|control| control.selected);
        match self.selected_option(select) {
            Some(old) if selected && old != option => {
                self.set_selectedness(old, false);
                self.set_selected_of(select, Some(option));
            }
            Some(_) => {}
            None if selected => self.set_selected_of(select, Some(option)),
            None => self.reset_select(select, None),
        }
        self.control_changed(select);
    }

    /// Runs HTML's steps for an option that moved out of a select.
    pub(super) fn option_left(&mut self, select: NodeId, option: NodeId) {
        if self.is_recorded_as_selected(select, option) {
            self.set_selected_of(select, None);
            self.reset_select(select, None);
        }
        self.control_changed(select);
    }

    /// Runs HTML's steps for an option that is about to be removed from its
    /// select and freed.
    pub(super) fn option_removing(&mut self, select: NodeId, option: NodeId) {
        if let Some(control) = self.control_mut(option) {
            control.selected = false;
        }
        if self.is_recorded_as_selected(select, option) {
            self.reset_select(select, Some(option));
        }
        self.control_changed(select);
    }
}

/// The picker.
impl Dom {
    /// Opens or closes the picker of the select `node`, and sets its `OPEN`
    /// flag. Its options are marked too, because the picker shows their
    /// checkmarks.
    ///
    /// Returns false, and changes nothing, for anything but a select.
    pub(crate) fn set_open(&mut self, node: NodeId, on: bool) -> bool {
        if self.control_kind(node) != Some(ControlKind::Select) {
            return false;
        }
        let index = node.index() as u32;
        if on {
            self.open_select = Some(index);
        } else if self.open_select == Some(index) {
            self.open_select = None;
        }
        if self.is_open(node) != on {
            // This fails only for what is no element.
            let _ = self.set_owned_state(node, ElementState::OPEN, on);
            self.mark_control(node);
            let options: Vec<NodeId> = self.options(node).collect();
            for option in options {
                self.mark_control(option);
            }
        }
        true
    }

    /// Whether the picker of the select `select` is open.
    fn is_open(&self, select: NodeId) -> bool {
        self.state(select).contains(ElementState::OPEN)
    }

    /// The select whose picker is open, if it is in the document.
    pub(crate) fn open_select(&self) -> Option<NodeId> {
        self.live_id(self.open_select?)
            .filter(|&select| self.is_open(select))
            .filter(|&select| self.is_connected(select))
    }

    /// The select whose open picker shows the option `option`.
    pub(crate) fn open_select_of(&self, option: NodeId) -> Option<NodeId> {
        self.select_of(option)
            .filter(|&select| self.is_open(select))
    }

    /// Closes the picker of a select that `moved` took out of the document,
    /// with itself or below it.
    pub(super) fn close_picker_outside(&mut self, moved: NodeId) {
        if let Some(select) = self.open_select.and_then(|index| self.live_id(index))
            && self.with_ancestors(select).any(|up| up == moved)
            && !self.is_connected(moved)
        {
            self.set_open(select, false);
        }
    }
}
