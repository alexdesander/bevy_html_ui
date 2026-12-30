//! The checkedness of checkboxes and radios, and what matches
//! `:indeterminate`.

use super::ControlKind;
use crate::{Dom, ElementState, NodeId};

impl Dom {
    /// Whether a checkbox or radio is checked. False for anything else.
    pub fn checked(&self, node: NodeId) -> bool {
        self.control(node)
            .is_some_and(|control| control.kind.is_checkable() && control.checked)
    }

    /// Checks or unchecks a checkbox or radio, as setting HTML's `checked`
    /// does. From then on its `checked` attribute does not change it any
    /// more. Checking a radio unchecks the others of its group.
    ///
    /// Fires no event. Returns false, and changes nothing, for anything
    /// else.
    pub fn set_checked(&mut self, node: NodeId, on: bool) -> bool {
        let Some(control) = self.control_mut(node) else {
            return false;
        };
        if !control.kind.is_checkable() {
            return false;
        }
        control.checked_dirty = true;
        self.set_checkedness(node, on);
        true
    }

    /// Whether a control matches `:indeterminate`: a checkbox whose
    /// indeterminate flag is set, a radio in whose group none is checked, or
    /// a progress without a `value`.
    pub fn indeterminate(&self, node: NodeId) -> bool {
        self.state(node).contains(ElementState::INDETERMINATE)
    }

    /// Sets the indeterminate flag of a checkbox, as HTML's `indeterminate`
    /// does. The checkbox then shows as neither checked nor unchecked,
    /// whatever its checkedness.
    ///
    /// Returns false, and changes nothing, for anything else.
    pub fn set_indeterminate(&mut self, node: NodeId, on: bool) -> bool {
        let Some(control) = self.control_mut(node) else {
            return false;
        };
        if control.kind != ControlKind::Checkbox {
            return false;
        }
        if control.indeterminate != on {
            control.indeterminate = on;
            self.control_changed(node);
        }
        true
    }

    /// Sets the checkedness of a checkbox or radio without making it dirty.
    /// Checking a radio in the document unchecks the others of its group.
    pub(super) fn set_checkedness(&mut self, node: NodeId, on: bool) {
        let Some(control) = self.control_mut(node) else {
            return;
        };
        let changed = control.checked != on;
        control.checked = on;
        let radio = control.kind == ControlKind::Radio;
        if changed {
            self.control_changed(node);
        }
        if radio {
            self.update_group(node);
        }
    }
}
