//! Radio groups: the radios of a document with the same non-empty `name`, of
//! which at most one is checked.

use std::collections::{HashMap, HashSet};

use smol_str::SmolStr;

use super::ControlKind;
use crate::{Dom, NodeId};

/// The radio groups of a document, by `name`.
#[derive(Clone, Default, Debug)]
pub(crate) struct Radios(HashMap<SmolStr, Group>);

/// The radios with one name. Nodes are given by their slots.
#[derive(Clone, Default, Debug)]
struct Group {
    /// Every radio with the name, in the document or not.
    members: HashSet<u32>,
    /// The one in the document that is checked.
    checked: Option<u32>,
}

impl Radios {
    /// Whether no radio has a name.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Dom {
    /// The name of the group of the radio `node`: its `name`, unless that is
    /// missing or empty.
    pub(crate) fn radio_name(&self, node: NodeId) -> Option<SmolStr> {
        if self.control_kind(node) != Some(ControlKind::Radio) {
            return None;
        }
        self.attribute(node, "name")
            .filter(|name| !name.is_empty())
            .map(SmolStr::from)
    }

    /// The radios in the document that are in the group of the radio `node`,
    /// itself included, in tree order. Empty for a radio without a name or
    /// outside of the document.
    pub(crate) fn radio_group(&self, node: NodeId) -> Vec<NodeId> {
        let Some(name) = self.radio_name(node).filter(|_| self.is_connected(node)) else {
            return Vec::new();
        };
        self.descendants(self.root())
            .filter(|&other| self.radio_name(other).as_ref() == Some(&name))
            .collect()
    }

    /// Whether a radio of the group `name` in the document is checked.
    pub(crate) fn group_has_checked(&self, name: &str) -> bool {
        self.radios
            .0
            .get(name)
            .is_some_and(|group| group.checked.is_some())
    }

    /// Whether the radio `node` or another one of its group is checked.
    pub(super) fn group_checked(&self, node: NodeId) -> bool {
        if self.checked(node) {
            return true;
        }
        if !self.is_connected(node) {
            return false;
        }
        self.radio_name(node)
            .is_some_and(|name| self.group_has_checked(&name))
    }

    /// The radios among `node` and the nodes below it.
    pub(super) fn radios_in(&self, node: NodeId) -> Vec<NodeId> {
        std::iter::once(node)
            .chain(self.descendants(node))
            .filter(|&below| self.control_kind(below) == Some(ControlKind::Radio))
            .collect()
    }

    /// Puts the radio `node` into the group of its name, and updates the
    /// group.
    pub(super) fn join_group(&mut self, node: NodeId) {
        if let Some(name) = self.radio_name(node) {
            let group = self.radios.0.entry(name).or_default();
            group.members.insert(node.index() as u32);
        }
        self.update_group(node);
    }

    /// Takes the radio `node` out of its group. This comes before its name or
    /// kind changes, or before it is freed.
    pub(super) fn leave_group(&mut self, node: NodeId) {
        let Some(name) = self.radio_name(node) else {
            return;
        };
        let index = node.index() as u32;
        let Some(group) = self.radios.0.get_mut(&name) else {
            return;
        };
        group.members.remove(&index);
        let was_checked = group.checked == Some(index);
        if was_checked {
            group.checked = None;
        }
        if group.members.is_empty() {
            self.radios.0.remove(&name);
        } else if was_checked {
            self.sync_group(&name);
        }
    }

    /// Brings the group of the radio `node` up to date with the checkedness
    /// of `node`, and with whether it is in the document.
    ///
    /// A checked radio in the document becomes the checked one of the group,
    /// and the one before is unchecked. The flags of the group follow.
    pub(super) fn update_group(&mut self, node: NodeId) {
        let Some(name) = self.radio_name(node) else {
            self.sync_flags(node);
            return;
        };
        let index = node.index() as u32;
        let checked = self.checked(node) && self.is_connected(node);
        let group = self.radios.0.entry(name.clone()).or_default();
        let before = group.checked;
        if checked {
            group.checked = Some(index);
        } else if before == Some(index) {
            group.checked = None;
        }
        let after = group.checked;
        if checked
            && let Some(old) = before.filter(|&old| old != index)
            && let Some(old) = self.live_id(old)
            && let Some(control) = self.control_mut(old)
        {
            control.checked = false;
            self.control_changed(old);
        }
        if before.is_some() != after.is_some() {
            self.sync_group(&name);
        } else {
            self.sync_flags(node);
        }
    }

    /// Updates every radio of the group `name` after the group got a checked
    /// one or lost it.
    fn sync_group(&mut self, name: &SmolStr) {
        let members: Vec<u32> = self
            .radios
            .0
            .get(name)
            .map(|group| group.members.iter().copied().collect())
            .unwrap_or_default();
        for member in members {
            if let Some(member) = self.live_id(member) {
                // The look of a radio shows whether it is `:indeterminate`.
                self.control_changed(member);
            }
        }
    }
}
