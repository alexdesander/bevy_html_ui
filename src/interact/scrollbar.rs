//! Scrollbars under the pointer, as in Chromium.
//!
//! A press on a thumb drags it: the thumb follows the pointer along its axis
//! until the release, wherever the pointer goes. A press on a track scrolls one
//! page toward the pointer.
//!
//! While either is held, moves of the pointer send no events. The release sends
//! `pointerup` to the scroll container, or to the root element for the
//! viewport, and no `click`.

use super::{Interaction, ScrollBehavior, parts::PointedParts};
use crate::{
    Document, NodeId,
    layout::{Axis, ScrollbarHit, ScrollbarPart},
};

/// A press of the primary button on a scrollbar, until its release.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct ScrollbarPress {
    /// The scroll container.
    pub(super) node: NodeId,
    part: ScrollbarHit,
    /// How far the pointer is from the start of the thumb, along its axis. In
    /// CSS px of the space of the scrollbar, and 0 for a track.
    grab: f32,
}

/// The coordinate of `point` along `axis`.
fn along(point: (f32, f32), axis: Axis) -> f32 {
    match axis {
        Axis::Horizontal => point.0,
        Axis::Vertical => point.1,
    }
}

impl Document {
    /// A press of the primary button at `(x, y)` on the scrollbar part `part`
    /// of `node`. Returns whether the part can be held.
    pub(super) fn press_scrollbar(
        &mut self,
        state: &mut Interaction,
        (node, part): (NodeId, ScrollbarHit),
        x: f32,
        y: f32,
    ) -> bool {
        let grab = match part {
            ScrollbarHit::Corner => return false,
            ScrollbarHit::Thumb { axis } => {
                let offset = along(self.scroll_offset(node).unwrap_or_default(), axis);
                let Some((thumb, point)) = self.thumb_at(node, axis, x, y) else {
                    return false;
                };
                // This moves nothing, but stops a glide where it is.
                self.scroll_to_with(node, f32::NAN, f32::NAN, ScrollBehavior::Instant);
                along(point, axis) - thumb.position(offset)
            }
            ScrollbarHit::Track { axis, before } => {
                let page = along(self.page_step(node), axis);
                let page = if before { -page } else { page };
                let behavior = self.user_scroll();
                match axis {
                    Axis::Horizontal => self.scroll_by_with(node, page, 0.0, behavior),
                    Axis::Vertical => self.scroll_by_with(node, 0.0, page, behavior),
                }
                0.0
            }
        };
        state.scrollbar.press = Some(ScrollbarPress { node, part, grab });
        true
    }

    /// Moves the held thumb to the pointer at `(x, y)`, and scrolls in
    /// proportion. A held track does nothing more.
    pub(super) fn drag_scrollbar(&mut self, state: &Interaction, x: f32, y: f32) {
        let Some(ScrollbarPress {
            node,
            part: ScrollbarHit::Thumb { axis },
            grab,
        }) = state.scrollbar.press
        else {
            return;
        };
        let Some((thumb, point)) = self.thumb_at(node, axis, x, y) else {
            return;
        };
        if thumb.travel <= 0.0 {
            return;
        }
        let position = (along(point, axis) - grab).max(0.0).min(thumb.travel);
        let offset = position * thumb.range / thumb.travel;
        let instant = ScrollBehavior::Instant;
        // NaN leaves the other axis where it is.
        match axis {
            Axis::Horizontal => self.scroll_to_with(node, offset, f32::NAN, instant),
            Axis::Vertical => self.scroll_to_with(node, f32::NAN, offset, instant),
        }
    }

    /// Sets which scrollbar part is hovered and which is active.
    pub(super) fn sync_scrollbar_parts(&mut self, state: &mut Interaction) {
        let hover = match (state.pointer.position, state.hover.chain.first()) {
            // Finding a part costs another hit test, so only where there may be
            // scrollbars.
            (Some((x, y)), Some(&node))
                if self.scroll_range(node).is_some() || self.scroller().is_some() =>
            {
                self.scrollbar_at(x, y)
            }
            _ => None,
        };
        let press = state.scrollbar.press;
        let pointed = PointedParts {
            hover,
            active: press.map(|press| (press.node, press.part)),
        };
        let elements = pointed.elements();
        for &node in &state.scrollbar.marked {
            if !elements.contains(&node) {
                self.set_scrollbar_part(node, ScrollbarPart::default());
            }
        }
        for &node in &elements {
            let (hover, active) = pointed.of(node);
            self.set_scrollbar_part(node, ScrollbarPart { hover, active });
        }
        state.scrollbar.marked = elements;
    }
}
