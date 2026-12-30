//! Tab order: elements with a positive `tabindex` in ascending order, then the
//! others in tree order, wrapping around.
//!
//! As in Chromium, a radio group has at most one stop: the checked radio, or
//! the first focusable one while none is checked. While a radio of the group
//! has focus, the others are no stops.

use std::collections::HashSet;

use smol_str::SmolStr;

use super::{Context, Interaction, navigate::Step};
use crate::{Document, Dom, NodeId};

/// A place in Tab order. Places compare in the order of the fields.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct TabPlace {
    /// The positive `tabindex`, or `i32::MAX` without one.
    index: i32,
    /// The place in tree order.
    tree: usize,
}

impl Document {
    /// Moves focus one step in Tab order, if there is a stop.
    pub(super) fn focus_in_tab_order(
        &mut self,
        state: &mut Interaction,
        from: Option<NodeId>,
        step: Step,
        context: &Context,
    ) {
        if let Some(node) = self.tab_neighbor(from, step) {
            self.focus_by_navigation(state, node, context);
        }
    }

    /// The stop beside `from`, or without `from` the first or the last one. An
    /// element that is no stop itself counts at its place in the tree.
    fn tab_neighbor(&self, from: Option<NodeId>, step: Step) -> Option<NodeId> {
        let dom = self.dom();
        let mut stops = Vec::new();
        let mut own = None;
        let mut groups_seen = HashSet::new();
        for (tree, node) in dom.descendants(dom.root()).enumerate() {
            let index = tabindex(dom, node);
            let place = TabPlace {
                index: index.filter(|&index| index > 0).unwrap_or(i32::MAX),
                tree,
            };
            if Some(node) == from {
                own = Some(place);
            }
            if self.is_focusable(node)
                && self.is_radio_stop(node, from, &mut groups_seen)
                && index.is_none_or(|index| index >= 0)
            {
                stops.push((place, node));
            }
        }
        stops.sort_by_key(|&(place, _)| place);
        let found = match step {
            Step::Next => stops
                .iter()
                .find(|&&(place, _)| own.is_some_and(|own| place > own))
                .or(stops.first()),
            Step::Previous => stops
                .iter()
                .rfind(|&&(place, _)| own.is_some_and(|own| place < own))
                .or(stops.last()),
        };
        found.map(|&(_, node)| node)
    }

    /// Whether the focusable `node` is a stop among the radios of its group,
    /// while `focused` has focus. What is no radio in a group is one.
    ///
    /// Call this for the focusable elements in tree order: `groups_seen`
    /// collects the groups whose first focusable radio was passed.
    fn is_radio_stop(
        &self,
        node: NodeId,
        focused: Option<NodeId>,
        groups_seen: &mut HashSet<SmolStr>,
    ) -> bool {
        let dom = self.dom();
        let Some(name) = dom.radio_name(node) else {
            return true;
        };
        let first = groups_seen.insert(name.clone());
        let in_group = |other: NodeId| {
            other != node
                && dom.radio_name(other).as_ref() == Some(&name)
                && dom.is_connected(other)
        };
        if focused.is_some_and(in_group) {
            return false;
        }
        dom.checked(node) || (first && !dom.group_has_checked(&name))
    }
}

/// The `tabindex` of an element, read as HTML reads integers. `None` if it is
/// missing or not valid.
pub(super) fn tabindex(dom: &Dom, node: NodeId) -> Option<i32> {
    let text = dom
        .attribute(node, "tabindex")?
        .trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    // HTML ignores what follows the digits.
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let value: i32 = text[..end].parse().ok()?;
    Some(if negative { -value } else { value })
}
