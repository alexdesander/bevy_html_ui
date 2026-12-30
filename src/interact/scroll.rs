//! Scrolling by the wheel and the keys: which scroll container takes the
//! scroll, and how far it goes.
//!
//! As in Chromium, the innermost container that can still move that way takes
//! the whole scroll. `scrollbar` has the scrolls that scrollbars make, and
//! `spatial` those of the arrows.

use super::{Key, KeyInput, ScrollBehavior};
use crate::{
    Document, NodeId,
    css::values::{Overflow, Position},
};

/// The part of the visible length that a page scrolls, as in Chromium. The rest
/// stays in view.
pub(super) const PAGE_FRACTION: f32 = 0.875;

/// Which containers can take a scroll.
impl Document {
    /// The scroll containers that move the element `node`, the innermost first
    /// and [`scroller`](Self::scroller) last.
    ///
    /// Only a container around the containing block of an element moves it:
    ///
    /// - An absolutely positioned box passes the containers inside its
    ///   positioned or transformed ancestor.
    /// - A fixed box passes those inside its transformed ancestor. Without such
    ///   an ancestor it passes all of them, also the viewport.
    pub(crate) fn scroll_chain(&self, node: NodeId) -> Vec<NodeId> {
        let scroller = self.scroller();
        let mut chain = Vec::new();
        let mut current = node;
        while let Some(next) = self.containing_element(current) {
            if Some(next) != scroller && self.scroll_range(next).is_some() {
                chain.push(next);
            }
            current = next;
        }
        let position = self.style(current).map(|style| style.position);
        if position != Some(Position::Fixed) {
            chain.extend(scroller);
        }
        chain
    }

    /// The nearest ancestor of `node` that its containing block is in. `None`
    /// at the root element, and for a fixed box without a transformed ancestor.
    fn containing_element(&self, node: NodeId) -> Option<NodeId> {
        let dom = self.dom();
        let position = self.style(node).map(|style| style.position);
        let contains = |up: NodeId| match (self.style(up), position) {
            (Some(style), Some(Position::Absolute)) => {
                style.is_transformed() || style.position != Position::Static
            }
            (Some(style), Some(Position::Fixed)) => style.is_transformed(),
            _ => true,
        };
        std::iter::successors(dom.parent(node), |&up| dom.parent(up))
            .take_while(|&up| dom.tag(up).is_some())
            .find(|&up| contains(up))
    }

    /// `node` if it is a scroll container, then the scroll containers around
    /// it.
    pub(crate) fn scrollers_from(&self, node: NodeId) -> Vec<NodeId> {
        let own =
            (Some(node) != self.scroller() && self.scroll_range(node).is_some()).then_some(node);
        own.into_iter().chain(self.scroll_chain(node)).collect()
    }

    /// The part of the user's scroll by `(dx, dy)` that the container `node`
    /// takes. `None` if it cannot move that way.
    ///
    /// The user does not scroll a textarea along an axis with
    /// `overflow: hidden`, though the caret does.
    pub(crate) fn user_scroll_taken(
        &self,
        node: NodeId,
        mut dx: f32,
        mut dy: f32,
        behavior: ScrollBehavior,
    ) -> Option<(f32, f32)> {
        let range = self.scroll_range(node)?;
        let offset = self.scroll_from(node, behavior)?;
        if self.multiline(node)
            && let Some(style) = self.style(node)
        {
            if style.overflow_x == Overflow::Hidden {
                dx = 0.;
            }
            if style.overflow_y == Overflow::Hidden {
                dy = 0.;
            }
        }
        let moves = |delta: f32, offset: f32, range: f32| {
            (delta > 0.0 && offset < range) || (delta < 0.0 && offset > 0.0)
        };
        (moves(dx, offset.0, range.0) || moves(dy, offset.1, range.1)).then_some((dx, dy))
    }
}

/// The wheel and the keys.
impl Document {
    /// Scrolls by `(dx, dy)` for the wheel over `hit`. Returns whether anything
    /// moved at once. A glide moves later.
    pub(super) fn wheel_scroll(&mut self, hit: Option<NodeId>, dx: f32, dy: f32) -> bool {
        let Some(hit) = hit else {
            return false;
        };
        let behavior = self.user_scroll();
        let target = self.scrollers_from(hit).into_iter().find_map(|node| {
            self.user_scroll_taken(node, dx, dy, behavior)
                .map(|delta| (node, delta))
        });
        let Some((node, (dx, dy))) = target else {
            return false;
        };
        let old = self.scroll_offset(node);
        self.scroll_by_with(node, dx, dy, behavior);
        self.scroll_offset(node) != old
    }

    /// How far a page scrolls the container `node` along x and y: a
    /// [fraction](PAGE_FRACTION) of its visible size, in whole px.
    pub(super) fn page_step(&self, node: NodeId) -> (f32, f32) {
        let port = self.scrollport(node).unwrap_or_default();
        let page = |size: f32| (size * PAGE_FRACTION).trunc().max(1.0);
        (page(port.width), page(port.height))
    }

    /// Scrolls for a press of PageUp, PageDown, Home or End. The container is
    /// the element `focused` or one around it, or with nothing focused the
    /// viewport.
    pub(super) fn scroll_key(&mut self, focused: Option<NodeId>, key: &KeyInput) {
        if !key.pressed || key.modifiers.makes_shortcut() {
            return;
        }
        let direction = match key.key {
            Key::PageUp | Key::Home => -1.0,
            Key::PageDown | Key::End => 1.0,
            _ => return,
        };
        let containers = match focused {
            Some(node) => self.scrollers_from(node),
            None => self.scroller().into_iter().collect(),
        };
        let behavior = self.user_scroll();
        let Some(node) = containers.into_iter().find(|&node| {
            self.user_scroll_taken(node, 0.0, direction, behavior)
                .is_some()
        }) else {
            return;
        };
        // NaN leaves an axis where it is.
        match key.key {
            Key::Home => self.scroll_to_with(node, f32::NAN, 0.0, behavior),
            Key::End => self.scroll_to_with(node, f32::NAN, f32::INFINITY, behavior),
            _ => {
                let page = self.page_step(node).1;
                self.scroll_by_with(node, 0.0, direction * page, behavior);
            }
        }
    }
}
