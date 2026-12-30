//! What a change of the tree does to the controls in it. The methods of
//! [`Dom`] that change attributes, text and places call these.

use super::{ControlKind, number::format_number, range::Range};
use crate::{Dom, NodeId};

/// Attributes.
impl Dom {
    /// Prepares the control `node` for a change of its attribute `name`,
    /// while the old value is still there.
    pub(crate) fn control_attribute_changing(&mut self, node: NodeId, name: &str) {
        let Some(kind) = self.control_kind(node) else {
            return;
        };
        let becomes_read_only = name == "readonly" && self.attribute(node, name).is_none();
        if name == "type" || becomes_read_only {
            self.interrupt_composition(node);
        }
        if matches!(name, "type" | "name") && kind == ControlKind::Radio {
            self.leave_group(node);
        }
    }

    /// Brings the control `node` up to date after its attribute `name`
    /// changed.
    pub(crate) fn control_attribute_changed(&mut self, node: NodeId, name: &str) {
        let Some(control) = self.control(node) else {
            return;
        };
        match (name, control.kind) {
            ("type", kind) if self.tag(node) == Some("input") => {
                self.input_type_changed(node, kind);
            }
            ("name", ControlKind::Radio) => self.join_group(node),
            ("checked", ControlKind::Checkbox | ControlKind::Radio) => {
                if !control.checked_dirty {
                    let on = self.attribute(node, name).is_some();
                    self.set_checkedness(node, on);
                }
            }
            ("selected", ControlKind::Option) => {
                if !control.selected_dirty {
                    let on = self.attribute(node, name).is_some();
                    self.option_selected(node, on);
                }
            }
            ("disabled", ControlKind::Option) => self.option_disabled(node),
            ("value" | "label", ControlKind::Option) => {
                if let Some(select) = self.select_of(node) {
                    self.control_changed(select);
                }
            }
            ("min" | "max" | "step", ControlKind::Range) => {
                if let Some(value) = &control.value {
                    let value = Range::of(self, node).sanitize(Some(value));
                    self.set_dirty_value(node, format_number(value));
                }
                self.control_changed(node);
            }
            ("disabled", ControlKind::Select) => {
                self.control_changed(node);
                let options: Vec<NodeId> = self.options(node).collect();
                for option in options {
                    self.control_changed(option);
                }
            }
            (
                "value" | "max" | "placeholder" | "readonly" | "disabled" | "size" | "rows"
                | "cols",
                _,
            ) => self.control_changed(node),
            _ => {}
        }
    }

    /// Gives an `input`, which was of the kind `old`, the kind of its `type`.
    fn input_type_changed(&mut self, node: NodeId, old: ControlKind) {
        let new = ControlKind::of_input(self.attribute(node, "type").unwrap_or_default());
        if new != old {
            // HTML keeps the value between the kinds whose value is a text
            // or number of its own, and sanitizes it for the new kind.
            let keeps_value = |kind| {
                matches!(
                    kind,
                    ControlKind::Text | ControlKind::Password | ControlKind::Range
                )
            };
            if let Some(control) = self.control_mut(node) {
                control.kind = new;
                if !(keeps_value(old) && keeps_value(new)) {
                    control.value = None;
                }
            }
            if self
                .control(node)
                .is_some_and(|control| control.value.is_some())
            {
                let sanitized = self.value(node);
                if let Some(control) = self.control_mut(node) {
                    control.value = sanitized;
                }
            }
            self.control_changed(node);
        }
        if new == ControlKind::Radio {
            self.join_group(node);
        }
    }
}

/// Text and places.
impl Dom {
    /// Follows a change of the text or the children of `node`, which can be
    /// the default value of a textarea or part of the label of an option.
    pub(crate) fn content_changed(&mut self, node: NodeId) {
        let is_default_value = self.control(node).is_some_and(|control| {
            control.kind == ControlKind::Textarea && control.value.is_none()
        });
        if is_default_value {
            self.control_changed(node);
        }
        if !self.has_options {
            return;
        }
        let option = self
            .with_ancestors(node)
            .find(|&up| self.control_kind(up) == Some(ControlKind::Option));
        if let Some(select) = option.and_then(|option| self.select_of(option)) {
            self.control_changed(select);
        }
    }

    /// Brings the controls among `node` and the nodes below it up to date
    /// after `node` was inserted. It came out of `old_parent`, and was in the
    /// document before if `was_connected`.
    pub(crate) fn control_moved(
        &mut self,
        node: NodeId,
        old_parent: Option<NodeId>,
        was_connected: bool,
    ) {
        if was_connected {
            self.close_picker_outside(node);
        }
        let parent = self.parent(node);
        for changed in [old_parent, parent].into_iter().flatten() {
            self.content_changed(changed);
        }
        if self.radios.is_empty() && !self.has_options {
            return;
        }
        if was_connected != self.is_connected(node) {
            for radio in self.radios_in(node) {
                self.update_group(radio);
            }
        }
        if self.control_kind(node) == Some(ControlKind::Option) {
            self.sync_flags(node);
            if let Some(old) = old_parent
                && Some(old) != parent
                && self.control_kind(old) == Some(ControlKind::Select)
            {
                self.option_left(old, node);
            }
            if let Some(select) = self.select_of(node) {
                self.option_inserted(select, node);
            }
        }
    }

    /// Brings the controls around `node` up to date before `node` and the
    /// nodes below it are removed from the tree and freed.
    pub(crate) fn control_removing(&mut self, node: NodeId) {
        if !self.radios.is_empty() {
            for radio in self.radios_in(node) {
                self.leave_group(radio);
            }
        }
        if self.control_kind(node) == Some(ControlKind::Option)
            && let Some(select) = self.select_of(node)
        {
            self.option_removing(select, node);
        }
    }
}
