//! Spatial navigation: focus moves to the nearest element in a direction.
//!
//! The rules are those of this UI, after the draft of CSS Spatial Navigation.
//! They work on the border boxes as they are shown, with transforms and scroll
//! offsets.
//!
//! The search starts in the nearest scroll container around the focused
//! element, or in the focused element if it scrolls itself. For each container:
//!
//! 1. If focusable elements in it lie in the direction, the one at the least
//!    [distance](spatial_distance) gets focus. Of equal ones, the first in tree
//!    order does.
//! 2. Otherwise the container scrolls by [`SCROLL_STEP`], if it can.
//! 3. Otherwise the search goes on in the next container around it, and last in
//!    the whole document.

use super::{Context, Interaction, Nav, navigate::Step};
use crate::{Document, NodeId, Rect};

/// How far spatial navigation scrolls a container without a candidate, in CSS
/// px.
pub(super) const SCROLL_STEP: f32 = 40.0;

/// The weight of the gap across the direction, for left and right. It is large,
/// so that focus stays in its row.
const ROW_WEIGHT: f32 = 30.0;

/// The weight of the gap across the direction, for up and down.
const COLUMN_WEIGHT: f32 = 2.0;

impl Document {
    /// Moves focus from `from` in the direction of `direction`. Without `from`,
    /// focus goes to the first element in Tab order.
    pub(super) fn focus_in_direction(
        &mut self,
        state: &mut Interaction,
        from: Option<NodeId>,
        direction: Nav,
        context: &Context,
    ) {
        let Some(from) = from else {
            self.focus_in_tab_order(state, None, Step::Next, context);
            return;
        };
        let Some(Some(origin)) = self.transformed_boxes(&[from]).pop() else {
            return;
        };
        // A textarea is left at once, even if it can scroll.
        let mut container = if !self.multiline(from) && self.scroll_range(from).is_some() {
            Some(from)
        } else {
            self.scroll_container(from)
        };
        loop {
            let scope = container.unwrap_or(self.dom().root());
            if let Some(node) = self.nearest_in_direction(scope, from, origin, direction) {
                self.focus_by_navigation(state, node, context);
                return;
            }
            let Some(scroller) = container else {
                return;
            };
            if self.scroll_step(scroller, direction) || Some(scroller) == self.scroller() {
                return;
            }
            container = self.scroll_container(scroller);
        }
    }

    /// The focusable element inside `scope` at the least distance from `from`,
    /// whose box is `origin`.
    fn nearest_in_direction(
        &self,
        scope: NodeId,
        from: NodeId,
        origin: Rect,
        direction: Nav,
    ) -> Option<NodeId> {
        let candidates: Vec<NodeId> = self
            .dom()
            .descendants(scope)
            .filter(|&node| node != from && self.is_focusable(node))
            .collect();
        let boxes = self.transformed_boxes(&candidates);
        let mut nearest: Option<(f32, NodeId)> = None;
        for (&node, rect) in candidates.iter().zip(boxes) {
            if let Some(distance) = rect.and_then(|rect| spatial_distance(origin, rect, direction))
                && nearest.is_none_or(|(least, _)| distance < least)
            {
                nearest = Some((distance, node));
            }
        }
        nearest.map(|(_, node)| node)
    }

    /// The nearest ancestor of `node` that is a scroll container.
    fn scroll_container(&self, node: NodeId) -> Option<NodeId> {
        let dom = self.dom();
        std::iter::successors(dom.parent(node), |&up| dom.parent(up))
            .find(|&up| self.scroll_range(up).is_some())
    }

    /// Scrolls `scroller` one step in the direction of `direction`. Returns
    /// whether its offset changed, or the offset that it glides to.
    fn scroll_step(&mut self, scroller: NodeId, direction: Nav) -> bool {
        let (dx, dy) = match direction {
            Nav::Up => (0.0, -SCROLL_STEP),
            Nav::Down => (0.0, SCROLL_STEP),
            Nav::Left => (-SCROLL_STEP, 0.0),
            Nav::Right => (SCROLL_STEP, 0.0),
            _ => return false,
        };
        let behavior = self.user_scroll();
        let old = self.scroll_from(scroller, behavior);
        self.scroll_by_with(scroller, dx, dy, behavior);
        old.is_some() && self.scroll_target(scroller) != old
    }
}

/// The extent of a box along one axis.
#[derive(Clone, Copy)]
struct Span {
    start: f32,
    end: f32,
}

impl Span {
    /// How far `other` begins after the end of this span, or 0.
    fn gap_to(self, other: Span) -> f32 {
        (other.start - self.end).max(0.0)
    }

    /// The length that both spans cover.
    fn shared(self, other: Span) -> f32 {
        (self.end.min(other.end) - self.start.max(other.start)).max(0.0)
    }
}

/// The distance from `origin` to `candidate` in the direction of `direction`.
///
/// `None` if the candidate does not lie in the direction. It does if its near
/// edge is not before that of `origin`, and its far edge is past that of
/// `origin`.
///
/// The distance is `A + B + C - D`:
///
/// - `A`: the distance between the closest points of the boxes
/// - `B`: the gap along the direction
/// - `C`: the gap across it, times [`ROW_WEIGHT`] or [`COLUMN_WEIGHT`]
/// - `D`: the square root of the area that both boxes cover
pub(super) fn spatial_distance(origin: Rect, candidate: Rect, direction: Nav) -> Option<f32> {
    // Spans along the direction grow in it.
    let along = |rect: Rect| match direction {
        Nav::Down => Some(vertical(rect)),
        Nav::Right => Some(horizontal(rect)),
        Nav::Up => Some(reversed(vertical(rect))),
        Nav::Left => Some(reversed(horizontal(rect))),
        _ => None,
    };
    let (from, to) = (along(origin)?, along(candidate)?);
    if to.start < from.start || to.end <= from.end {
        return None;
    }
    let (from_across, to_across, weight) = match direction {
        Nav::Up | Nav::Down => (horizontal(origin), horizontal(candidate), COLUMN_WEIGHT),
        _ => (vertical(origin), vertical(candidate), ROW_WEIGHT),
    };
    let gap = from.gap_to(to);
    let side = from_across
        .gap_to(to_across)
        .max(to_across.gap_to(from_across));
    let shared = from.shared(to) * from_across.shared(to_across);
    Some(gap.hypot(side) + gap + side * weight - shared.sqrt())
}

fn horizontal(rect: Rect) -> Span {
    Span {
        start: rect.x,
        end: rect.x + rect.width,
    }
}

fn vertical(rect: Rect) -> Span {
    Span {
        start: rect.y,
        end: rect.y + rect.height,
    }
}

fn reversed(span: Span) -> Span {
    Span {
        start: -span.end,
        end: -span.start,
    }
}
