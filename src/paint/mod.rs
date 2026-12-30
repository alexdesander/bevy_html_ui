//! Painting: turns a laid-out document into a [`DisplayList`], the items that a
//! renderer draws in order.
//!
//! # Files
//!
//! What a display list is made of:
//!
//! | File | What it holds |
//! | --- | --- |
//! | `item` | [`Item`] and what it is made of, such as [`Paint`] and [`Clip`] |
//! | `radii` | [`Radii`] and [`RoundedRect`] |
//! | `transform` | [`Transform`] |
//! | `text_runs` | the glyph runs of the text items |
//! | `list_change` | how a list differs from an earlier one |
//!
//! How it is made:
//!
//! | File | What it does |
//! | --- | --- |
//! | `stacking` | finds the painting order, and what moves and clips each part |
//! | `build` | paints a whole document |
//! | `repaint` | paints only what changed again |
//! | `kept` | keeps what the updates need, and does the cheapest of them |
//! | `painted_box`, `line_box` | boxes, and the boxes of inline elements on lines |
//! | `background`, `replaced`, `border_image` | place images |
//! | `gradient`, `shadow`, `clip` | compute gradients, shadows and merged clips |
//! | `geometry` | rounds lengths and rectangles to pixels |
//!
//! What else uses the painting order:
//!
//! | File | What it does |
//! | --- | --- |
//! | `hit` | finds the elements at a point |
//! | `inspect` | finds the boxes of an element and highlights them |
//!
//! # Pixels
//!
//! Items are in physical pixels. As in Chromium, each edge of a box is rounded
//! to a whole pixel on its own, so the size of a box is what its edges leave.
//! Border widths are whole pixels. A clip is a padding box that is rounded the
//! same way, with the corners of the inner edge of the border.
//!
//! # Spaces
//!
//! A transformed box and its content are in a space of their own. So is the
//! content of a scroll container. Edges are rounded within the space, and a
//! [`Transform`] maps the space to the document. A scroll or an animated
//! transform then changes only that transform, not the items.
//!
//! # Size
//!
//! A list holds at most [`MAX_PAINT_ITEMS`](crate::limits::MAX_PAINT_ITEMS)
//! items, and the stops of gradients count toward that. An image is one item,
//! however often it repeats. The number of items depends only on the boxes,
//! lines and layers of a document, not on its size in pixels.

mod background;
mod border_image;
mod build;
mod clip;
mod geometry;
mod gradient;
mod hit;
mod inspect;
mod item;
mod kept;
mod line_box;
mod list_change;
mod painted_box;
mod radii;
mod repaint;
mod replaced;
mod shadow;
mod stacking;
#[cfg(test)]
mod tests;
mod text_runs;
mod transform;

pub(crate) use build::{build, sweeps};
pub(crate) use hit::{element_at, elements_at};
pub(crate) use inspect::inspect;
pub(crate) use item::bytes;
pub use item::{Clip, Gradient, GradientLine, GradientStop, InlineKey, Item, Paint, Tiling};
pub(crate) use kept::Kept;
pub(crate) use list_change::{ListChange, Splice};
pub use radii::{Radii, RoundedRect};
pub(crate) use repaint::repaint;
#[cfg(test)]
pub(crate) use stacking::SCENES_BUILT;
pub(crate) use stacking::{KeptScene, Scene, Step};
pub(crate) use text_runs::{PaintedDecoration, PaintedRun, TextRuns};
pub use transform::Transform;
pub(crate) use transform::{multiply_matrices, sin_cos_degrees};

/// What a document paints, in order. All places are in physical pixels from the
/// origin of the document.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct DisplayList {
    /// What to paint, in painting order.
    pub items: Vec<Item>,
    /// The clips that items name by index.
    pub clips: Vec<Clip>,
    /// The transforms that items and clips name by index. Each maps pixels of
    /// its space to pixels of the document. One that an item names can be
    /// inverted.
    pub transforms: Vec<Transform>,
    /// How much shows of each group, which [`Item::BeginGroup`] names by index:
    /// more than 0 and less than 1.
    pub opacities: Vec<f32>,
    /// The width and height of the viewport, in pixels.
    pub size: (u32, u32),
    /// A number that changes exactly when the content of the list does. The text
    /// that its [`Item::Text`] items name counts as content.
    pub revision: u64,
    /// A digest of the glyphs of all text with their places and colors, which
    /// the items do not hold.
    pub(crate) text: u64,
    /// How many of the last items are the debug highlight. It is above
    /// everything and outside of all groups.
    pub(crate) highlight: usize,
    /// Whether the list is full, so that items are missing.
    pub(crate) cut: bool,
    /// Whether there are too many groups, so that some fade their items one by
    /// one.
    pub(crate) flattened: bool,
    /// How the list differs from an earlier one. `None` after a new build.
    pub(crate) change: Option<ListChange>,
}

impl DisplayList {
    /// Replaces the debug highlight at the end of the list with `items`.
    pub(crate) fn set_highlight(&mut self, items: Vec<Item>) {
        self.items.truncate(self.items.len() - self.highlight);
        self.highlight = items.len();
        self.items.extend(items);
    }

    /// Whether the two lists paint the same. Their revisions can differ.
    pub(crate) fn same_content(&self, other: &DisplayList) -> bool {
        self.items == other.items
            && self.clips == other.clips
            && self.transforms == other.transforms
            && self.opacities == other.opacities
            && self.size == other.size
            && self.text == other.text
    }

    /// Whether the text of `item` is put on whole pixels and hinted. It is if
    /// the item has no transform, or one that moves it by whole pixels.
    pub(crate) fn snaps(&self, item: &Item) -> bool {
        item.transform()
            .and_then(|index| self.transforms.get(index as usize))
            .is_none_or(|transform| transform.keeps_pixels())
    }
}
