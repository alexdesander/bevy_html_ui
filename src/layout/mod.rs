//! Layout: gives every element of a styled document its boxes, sizes and
//! places.
//!
//! [`BoxTree`] holds the boxes that a document generates. [`BoxTree::lay_out`]
//! lays them out: taffy runs the block, flex and out-of-flow algorithms, and
//! parley shapes text and breaks it into lines. All sizes are in CSS px and
//! are not rounded to pixels.
//!
//! | To find | See |
//! | --- | --- |
//! | which boxes an element gets | `boxes/` |
//! | the order of the work in one layout | `lay_out.rs` |
//! | how changed text is shaped and laid out alone | `shaping.rs`, `relayout.rs` |
//! | how taffy sees the boxes and their styles | `tree/`, `style/` |
//! | text, lines, carets | `inline/`, `text/` |
//! | positions in the document | `place.rs` |
//! | open pickers | `top_layer.rs` |
//! | images, scrollbars, sliders | `replaced.rs`, `scrollbar.rs`, `slider.rs` |
//!
//! Layout works on what changed. taffy's cache in each box answers for the
//! boxes that did not, and [`LayoutChanges`] tells paint which boxes and
//! inline roots may look different.

mod boxes;
mod inline;
mod lay_out;
mod place;
mod relayout;
mod replaced;
mod scrollbar;
mod shaping;
mod slider;
mod style;
#[cfg(test)]
pub(crate) mod tests;
mod text;
mod top_layer;
mod tree;
mod viewport;

pub(crate) use boxes::{
    BoxId, BoxKind, BoxTree, Caret, Composition, Highlight, LayoutBox, LayoutChanges, Refresh,
    SplitElement,
};
#[cfg(test)]
pub(crate) use inline::RUN_VISITS;
pub(crate) use inline::{DecorationLine, InlineLayout, TextRun};
pub(crate) use lay_out::LayoutWork;
pub use scrollbar::{Axis, ScrollbarHit, ScrollbarPart};
pub(crate) use scrollbar::{Bars, Thumb, bars, viewport_bars};
pub(crate) use shaping::Shaped;
pub(crate) use slider::Slider;
pub use slider::{SliderHit, SliderPart};
pub(crate) use style::{borders, extent, layout_unit, paddings, scrolls};
pub(crate) use text::Shapers;
pub(crate) use viewport::viewport_element;

/// A rectangle in CSS px.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Rect {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

impl Rect {
    /// The smallest rectangle around both. One without area does not count
    /// beside another, as in `getBoundingClientRect`.
    pub(crate) fn union(self, other: Rect) -> Rect {
        let empty = |rect: Rect| rect.width <= 0.0 || rect.height <= 0.0;
        if empty(other) {
            return self;
        }
        if empty(self) {
            return other;
        }
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }

    /// Whether the point `(x, y)` is in the rectangle. The right and bottom
    /// edges are not.
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// The rectangle moved from the origin to the top left corner of
    /// `origin`.
    pub(crate) fn translate(self, origin: Rect) -> Rect {
        Rect {
            x: origin.x + self.x,
            y: origin.y + self.y,
            ..self
        }
    }
}
