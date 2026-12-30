//! Rectangles as their four edges, which is how the shaders take them.

use crate::Rect;

/// The left, top, right and bottom edge of a rectangle, in pixels.
pub(super) type Edges = [f32; 4];

/// The edges of an area without pixels. The [`union`] with it changes nothing.
pub(super) const NOTHING: Edges = [
    f32::INFINITY,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::NEG_INFINITY,
];

#[inline]
pub(super) fn edges(rect: Rect) -> Edges {
    [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height]
}

/// The smallest rectangle that holds both.
#[inline]
pub(super) fn union(a: Edges, b: Edges) -> Edges {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// What the two have in common. Without an overlap, the right edge is left of
/// the left one, or the bottom edge above the top one.
#[inline]
pub(super) fn intersection(a: Edges, b: Edges) -> Edges {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

/// The rectangle, larger by `x` on the left and right, and by `y` above and
/// below.
#[inline]
pub(super) fn grown([left, top, right, bottom]: Edges, [x, y]: [f32; 2]) -> Edges {
    [left - x, top - y, right + x, bottom + y]
}
