//! Merging of nested clips: which of them are one rounded rectangle together.

use super::{Clip, RoundedRect, geometry::intersection};
use crate::Rect;

/// The overlap of two rounded rectangles, where it is a rounded rectangle too.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Overlap {
    /// It is the inner one.
    Inner,
    /// It is the one around it.
    Around,
    /// It is the overlap of the two rectangles, which have no round corners.
    Rect,
}

impl Overlap {
    /// The overlap of `inner` and `around`. `None` if it is not a rounded
    /// rectangle, or if this simple check does not find that it is one.
    pub(super) fn of(inner: RoundedRect, around: RoundedRect) -> Option<Overlap> {
        if inner.radii.is_zero() && around.radii.is_zero() {
            Some(Overlap::Rect)
        } else if contains_rect(around, inner.rect) {
            Some(Overlap::Inner)
        } else if contains_rect(inner, around.rect) {
            Some(Overlap::Around)
        } else {
            None
        }
    }
}

/// Whether all of `rect` lies in `outer`. As `outer` is convex, it is enough
/// to look at the corners of `rect`.
fn contains_rect(outer: RoundedRect, rect: Rect) -> bool {
    let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
    [
        (rect.x, rect.y),
        (right, rect.y),
        (right, bottom),
        (rect.x, bottom),
    ]
    .into_iter()
    .all(|(x, y)| contains_point(outer, x, y))
}

/// Whether the point `(x, y)` lies in `outer` or on its edge.
fn contains_point(outer: RoundedRect, x: f32, y: f32) -> bool {
    let Rect {
        x: left,
        y: top,
        width,
        height,
    } = outer.rect;
    let (right, bottom) = (left + width, top + height);
    // For each corner, how far the point is inside its two sides.
    let corners = [
        (outer.radii.top_left, x - left, y - top),
        (outer.radii.top_right, right - x, y - top),
        (outer.radii.bottom_right, right - x, bottom - y),
        (outer.radii.bottom_left, x - left, bottom - y),
    ];
    corners.into_iter().all(|([rx, ry], dx, dy)| {
        let in_corner = dx < rx && dy < ry;
        dx >= 0.0
            && dy >= 0.0
            && (!in_corner || (1.0 - dx / rx).powi(2) + (1.0 - dy / ry).powi(2) <= 1.0)
    })
}

impl Clip {
    /// The clip merged with those of `clips` around it, as far as they are in
    /// the same space and the result is one rounded rectangle.
    pub(super) fn merged(mut self, clips: &[Clip]) -> Clip {
        while let Some(around) = self.parent.and_then(|parent| clips.get(parent as usize))
            && around.transform == self.transform
            && let Some(overlap) = Overlap::of(self.shape(), around.shape())
        {
            match overlap {
                Overlap::Inner => {}
                Overlap::Around => (self.rect, self.radii) = (around.rect, around.radii),
                Overlap::Rect => self.rect = intersection(self.rect, around.rect),
            }
            self.parent = around.parent;
        }
        self
    }

    fn shape(&self) -> RoundedRect {
        RoundedRect {
            rect: self.rect,
            radii: self.radii,
        }
    }
}
