//! The state flags of a control, which follow from its attributes and state.

use super::{Control, ControlKind};
use crate::{Dom, ElementState, NodeId};

impl Dom {
    /// Marks what a control shows as changed, and updates its flags.
    pub(super) fn control_changed(&mut self, node: NodeId) {
        self.mark_control(node);
        self.sync_flags(node);
    }

    /// The flags that the control `node` has by its attributes and state.
    pub(crate) fn control_flags(&self, node: NodeId) -> ElementState {
        let Some(control) = self.control(node) else {
            return ElementState::empty();
        };
        let mut flags = ElementState::empty();
        let has = |name: &str| self.attribute(node, name).is_some();
        let disabled = self.is_disabled(node, control);
        if disabled {
            flags |= ElementState::DISABLED;
        }
        let indeterminate = match control.kind {
            ControlKind::Checkbox => control.indeterminate,
            ControlKind::Radio => !self.group_checked(node),
            ControlKind::Progress => !has("value"),
            _ => false,
        };
        if indeterminate {
            flags |= ElementState::INDETERMINATE;
        }
        let checked = match control.kind {
            ControlKind::Checkbox | ControlKind::Radio => control.checked,
            ControlKind::Option => control.selected,
            _ => false,
        };
        if checked {
            flags |= ElementState::CHECKED;
        }
        if control.kind.is_text() {
            if !disabled && !has("readonly") {
                flags |= ElementState::READ_WRITE;
            }
            // Recorded from Chromium: any `placeholder` counts, even an
            // empty one.
            if has("placeholder") && self.value(node).is_some_and(|value| value.is_empty()) {
                flags |= ElementState::PLACEHOLDER_SHOWN;
            }
        }
        flags
    }

    fn is_disabled(&self, node: NodeId, control: &Control) -> bool {
        let has_attribute = |node: NodeId| self.attribute(node, "disabled").is_some();
        if !control.kind.can_be_disabled() {
            return false;
        }
        // Recorded from Chromium: the options of a disabled select are
        // disabled too.
        has_attribute(node)
            || (control.kind == ControlKind::Option
                && self.select_of(node).is_some_and(has_attribute))
    }
}
