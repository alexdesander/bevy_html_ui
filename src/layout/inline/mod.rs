//! Inline layout: the text and inline elements of one inline root, shaped by
//! parley and broken into lines.
//!
//! An inline root is a block container whose content is text, inline elements
//! and atomic inlines. [`InlineLayout`] holds that content and goes through
//! these steps:
//!
//! | Step | File | What it does |
//! | --- | --- | --- |
//! | Walk | `walk.rs` | lists the content as spans and edges, for parley and paint |
//! | Shape | `shape.rs` | turns the text into glyphs, once |
//! | Break | `lines.rs`, `tabs.rs` | breaks the lines, for each width layout asks about |
//! | Measure | `measure.rs` | answers how large the lines are |
//! | Place | `place.rs` | finds the box of every text and element on every line |
//!
//! `placed.rs` keeps the result of the last placing. `text_runs.rs`,
//! `layers.rs` and `caret.rs` read it for paint and for text fields.
//! `reuse.rs` avoids shaping and layout after small changes.
//!
//! # Spans and edge boxes
//!
//! Each text node and each inline element is a parley style span of its own,
//! so that every glyph run names the node it belongs to.
//!
//! The span of an element starts with an *edge box*: an in-flow box without
//! height that is as wide as the element's start margin, border and padding.
//! It also tells where the element and its baseline are on a line. An element
//! with an end margin, border or padding ends with a second edge box.
//!
//! An edge box hides the characters on its two sides from each other, and
//! with them the break opportunity between them. Where both sides are
//! content, the walk puts a copy of the far character beside the box, at font
//! size 0. The copy goes on the side where the line may break: before a box
//! that starts an element, after a box that ends one. The line breaking rules
//! of the text then decide between the character and its copy.

mod caret;
mod decorations;
mod layers;
mod lines;
mod measure;
mod place;
mod placed;
mod reuse;
mod shape;
mod spans;
mod tabs;
#[cfg(test)]
mod tests;
mod text_builder;
mod text_runs;
mod walk;
mod white_space;

use parley::Layout;

pub(crate) use decorations::DecorationLine;
use layers::Layers;
use lines::{Frame, LineItem};
use measure::MeasureCache;
pub(super) use measure::{Constraint, Measure};
use placed::Placed;
pub(super) use placed::{PlacedBox, PlacedIn};
pub(super) use reuse::SingleLine;
pub(super) use shape::KnownKey;
pub(super) use spans::{Edge, EdgeSize, InlineItem};
use spans::{InlineRun, Span};
#[cfg(test)]
pub(super) use text_runs::FRAGMENT_VISITS;
#[cfg(test)]
pub(crate) use text_runs::RUN_VISITS;
pub(crate) use text_runs::TextRun;

use super::{BoxTree, text::ShapeKey};
use crate::{ControlKind, Dom, Owner, css::values::TextAlign, style::Styles};

/// The content of an inline root, shaped, with its lines.
pub(crate) struct InlineLayout {
    /// The content, in order.
    pub(crate) items: Vec<InlineItem>,
    /// The element whose style is the root's: the inline root's own, or the
    /// block container's for an anonymous root.
    pub(crate) style_node: Owner,
    /// How each span paints. A span is named by its index in this list; span
    /// 0 is the root's.
    pub(crate) runs: Vec<InlineRun>,
    /// What each span is. Parallel to `runs`.
    spans: Vec<Span>,
    /// Which layer each span and box paints in.
    layers: Layers,
    /// The inline boxes of the layout, by their id.
    edges: Vec<Edge>,
    /// The size each of `edges` has in the layout.
    sizes: Vec<EdgeSize>,
    /// For each of `edges`, its index among the inline boxes of the parley
    /// layout. Empty if nothing was shaped.
    box_index: Vec<usize>,
    shaped: ShapedText,
    /// The advance of a space in the root's font. A tab stop is eight of
    /// them. It is 0 if the content has no tab with a box.
    space: f32,
    /// What the lines were last broken for. `None` if they must be broken
    /// before they are read.
    broken: Option<Constraint>,
    measures: MeasureCache,
    /// The height of the containing block, if it is definite and the size of
    /// an atomic inline refers to it.
    height: Option<f32>,
    /// Whether the content passed [`MAX_INLINE_SPANS`], so that some elements
    /// and texts have no span of their own.
    ///
    /// [`MAX_INLINE_SPANS`]: crate::limits::MAX_INLINE_SPANS
    pub(crate) crowded: bool,
    /// The kind of the text field whose text this root lays out, if any.
    field: Option<ControlKind>,
    /// The lines as last placed.
    pub(crate) placed: Placed,
}

/// The shaped text of an inline root, with its lines.
///
/// The box tree keeps the earlier values of short texts for
/// [`InlineLayout::reuse_text`].
#[derive(Default)]
pub(super) struct ShapedText {
    /// What the text was shaped from. `None` before the first shaping.
    key: Option<ShapeKey>,
    /// The digest of `key`. It stands for the glyphs shaped from it.
    hash: u64,
    /// The brush of each glyph run is the index of its span. The copies
    /// beside edge boxes belong to the root's span and have font size 0.
    layout: Layout<u32>,
    /// The text as parley laid it out: after white space processing, with a
    /// U+FFFC for each in-flow box, a mark before each edge box, and the
    /// copies beside them.
    text: String,
    /// The width and alignment the lines were broken for ahead of time, by a
    /// shaping worker or before the text was kept. Layout takes these lines
    /// if it asks for the same.
    prepared: Option<(f32, TextAlign)>,
    /// Where each line went when the lines were last broken.
    frames: Vec<Frame>,
    /// What is on those lines, in order.
    line_items: Vec<LineItem>,
}

/// What the content of an inline root is read from.
#[derive(Clone, Copy)]
pub(super) struct ContentSource<'a> {
    pub(super) dom: &'a Dom,
    pub(super) styles: &'a Styles,
    pub(super) boxes: &'a BoxTree,
}

impl InlineLayout {
    /// The layout of `items`, before shaping.
    pub(super) fn new(items: Vec<InlineItem>, style_node: Owner) -> InlineLayout {
        InlineLayout {
            items,
            style_node,
            runs: Vec::new(),
            spans: Vec::new(),
            layers: Layers::default(),
            edges: Vec::new(),
            sizes: Vec::new(),
            box_index: Vec::new(),
            shaped: ShapedText::default(),
            space: 0.0,
            broken: None,
            measures: MeasureCache::default(),
            height: None,
            crowded: false,
            field: None,
            placed: Placed::default(),
        }
    }

    /// What the text was shaped from. `None` before the first shaping.
    pub(super) fn shape_key(&self) -> Option<&ShapeKey> {
        self.shaped.key.as_ref()
    }

    pub(super) fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The size that the box of the edge `edge` has in the layout.
    pub(super) fn size(&self, edge: usize) -> EdgeSize {
        self.sizes.get(edge).copied().unwrap_or_default()
    }

    /// Whether the content holds a tab with a box.
    pub(super) fn has_tabs(&self) -> bool {
        self.space > 0.0
    }

    /// The height that percentages of the atomic inlines refer to.
    pub(super) fn height(&self) -> Option<f32> {
        self.height
    }

    /// Sets the height that percentages of the atomic inlines refer to.
    ///
    /// Forgets what was measured with another height.
    pub(super) fn set_height(&mut self, height: Option<f32>) {
        if self.height != height {
            self.height = height;
            self.forget_measures();
        }
    }
}
