//! The boxes of an inline element, one on each line that it is on.

use super::geometry::{Corners, Sides};
use crate::{Rect, layout::InlineLayout};

/// The box of an inline element on one line.
pub(super) struct LineBox {
    /// The box in CSS px of the space of the inline root.
    pub(super) rect: Rect,
    pub(super) edges: LineEdges,
}

/// Which side edges of an inline element are on a line. The start is on its
/// first line, and the end on its last one. Where a line cuts the element,
/// there is no border, padding or round corner.
#[derive(Clone, Copy)]
pub(super) struct LineEdges {
    pub(super) left: bool,
    pub(super) right: bool,
}

impl LineEdges {
    /// Which sides of the box are the element's own.
    pub(super) fn sides(self) -> Sides<bool> {
        [true, self.right, true, self.left]
    }

    /// Which corners of the box can be round.
    pub(super) fn rounded_corners(self) -> Corners<bool> {
        [self.left, self.right, self.right, self.left]
    }
}

/// The boxes of the inline element `span` of `inline`, in the order of the
/// lines. `origin` is the border box of the inline root.
pub(super) fn line_boxes(
    inline: &InlineLayout,
    span: u32,
    origin: Rect,
) -> impl Iterator<Item = LineBox> {
    let (mut starts, ends) = inline.span_sides(span);
    let mut fragments = inline.span_fragments(span).peekable();
    std::iter::from_fn(move || {
        let rect = fragments.next()?.rect.translate(origin);
        let left = std::mem::replace(&mut starts, false);
        let right = ends && fragments.peek().is_none();
        Some(LineBox {
            rect,
            edges: LineEdges { left, right },
        })
    })
}
