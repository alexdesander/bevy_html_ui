//! The items of a [`DisplayList`](super::DisplayList) and what they are made
//! of.

use std::sync::Arc;

use super::{Radii, RoundedRect};
use crate::{ImageId, Owner, Rect, css::values::Color, layout::BoxId};

/// One thing to draw.
///
/// The fields mean the same in every kind of item:
///
/// - `node` is the element or pseudo-element that the item paints for.
/// - Rectangles are in pixels of the space that `transform` maps to the
///   document. Without a transform they are in pixels of the document.
/// - Colors are sRGB bytes with straight alpha, in the order red, green, blue,
///   alpha. They are exactly those of the computed color.
/// - Lists of sides go top, right, bottom, left.
/// - `clip` indexes [`DisplayList::clips`](super::DisplayList::clips), and
///   `transform` indexes
///   [`DisplayList::transforms`](super::DisplayList::transforms).
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum Item {
    /// A rectangle filled with a color, with rounded corners.
    Fill {
        /// The element it paints for.
        node: Owner,
        /// The rectangle, in pixels.
        rect: Rect,
        /// Its corners.
        radii: Radii,
        /// The color.
        color: [u8; 4],
        /// The clip, if any.
        clip: Option<u32>,
        /// The transform, if any.
        transform: Option<u32>,
    },
    /// A rectangle painted with the tiles of an image, with rounded corners.
    ///
    /// Nothing paints in the gaps between the tiles. Along an axis that does
    /// not repeat, nothing paints beyond the one tile either.
    Image {
        /// The element it paints for.
        node: Owner,
        /// The rectangle, in pixels.
        rect: Rect,
        /// Its corners.
        radii: Radii,
        /// What a tile shows.
        paint: Paint,
        /// Where the tiles are.
        tiling: Tiling,
        /// The part of an image file that fills a tile, in pixels of the
        /// file. `None` for the whole file.
        source: Option<Rect>,
        /// The clip, if any.
        clip: Option<u32>,
        /// The transform, if any.
        transform: Option<u32>,
    },
    /// A solid border inside a border box.
    Border {
        /// The element it paints for.
        node: Owner,
        /// The border box, in pixels.
        rect: Rect,
        /// The corners of the outer edge.
        radii: Radii,
        /// The width of each side, in whole pixels.
        widths: [f32; 4],
        /// The color of each side.
        colors: [[u8; 4]; 4],
        /// The clip, if any.
        clip: Option<u32>,
        /// The transform, if any.
        transform: Option<u32>,
    },
    /// A box shadow.
    ///
    /// An outer shadow is the blurred `shape`, shown only outside `rect`. An
    /// inset shadow is everything around the blurred `shape`, shown only
    /// inside `rect`.
    Shadow {
        /// The element it paints for.
        node: Owner,
        /// The rectangle that is cut out of an outer shadow, or that clips an
        /// inset one, in pixels.
        rect: Rect,
        /// The corners of `rect`.
        radii: Radii,
        /// What casts an outer shadow, or the hole in what casts an inset
        /// one.
        shape: RoundedRect,
        /// Twice the standard deviation of the blur, in pixels.
        blur: f32,
        /// The color.
        color: [u8; 4],
        /// Whether the shadow is inside `rect`.
        inset: bool,
        /// The clip, if any.
        clip: Option<u32>,
        /// The transform, if any.
        transform: Option<u32>,
    },
    /// Text of an inline root. `Document::text_runs` gives its glyph runs.
    Text {
        /// The element whose inline root holds the text.
        node: Owner,
        /// Which text it is.
        inline: InlineKey,
        /// The top left corner of the inline root's border box, in pixels. It
        /// is not rounded to whole pixels.
        origin: (f32, f32),
        /// The clip, if any.
        clip: Option<u32>,
        /// The transform, if any.
        transform: Option<u32>,
    },
    /// The start of a group: the items up to the matching [`Item::EndGroup`],
    /// which fade together. Groups can nest.
    BeginGroup {
        /// The element that fades.
        node: Owner,
        /// Which of [`DisplayList::opacities`](super::DisplayList::opacities)
        /// says how much of the group shows.
        opacity: u32,
        /// Whether the items are drawn into a picture that then fades as a
        /// whole.
        ///
        /// If not, each item fades by itself. That looks the same for a single
        /// item that does not overlap itself. It is also what happens to all
        /// groups beyond [`MAX_GROUPS`](crate::limits::MAX_GROUPS) and
        /// [`MAX_GROUP_DEPTH`](crate::limits::MAX_GROUP_DEPTH).
        picture: bool,
    },
    /// The end of the group that began last among the open ones.
    EndGroup,
}

// Every paint writes, compares and drops a list of items, so they stay small.
const _: () = assert!(size_of::<Item>() <= 152);

impl Item {
    /// Which of [`DisplayList::clips`](super::DisplayList::clips) clips it,
    /// if any.
    pub fn clip(&self) -> Option<u32> {
        match self {
            Item::Fill { clip, .. }
            | Item::Image { clip, .. }
            | Item::Border { clip, .. }
            | Item::Shadow { clip, .. }
            | Item::Text { clip, .. } => *clip,
            Item::BeginGroup { .. } | Item::EndGroup => None,
        }
    }

    /// Which of [`DisplayList::transforms`](super::DisplayList::transforms)
    /// it is in, if any.
    pub fn transform(&self) -> Option<u32> {
        match self {
            Item::Fill { transform, .. }
            | Item::Image { transform, .. }
            | Item::Border { transform, .. }
            | Item::Shadow { transform, .. }
            | Item::Text { transform, .. } => *transform,
            Item::BeginGroup { .. } | Item::EndGroup => None,
        }
    }
}

/// What an area is painted with.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum Paint {
    /// One color, as sRGB bytes with straight alpha.
    Color([u8; 4]),
    /// A gradient, in pixels from the top left of the tile.
    Gradient(Arc<Gradient>),
    /// An image file, which fills the tile.
    Image {
        /// Which of [`Document::images`](crate::Document::images).
        id: ImageId,
        /// Whether the pixels of the file keep hard edges when it is drawn in
        /// another size than its own. Otherwise they are smoothed.
        pixelated: bool,
    },
}

impl Paint {
    /// Whether nothing shows through it.
    pub(super) fn is_opaque(&self) -> bool {
        match self {
            Paint::Color(color) => color[3] == 255,
            Paint::Gradient(gradient) => gradient.stops.iter().all(|stop| stop.color[3] == 255),
            // The document knows the size of a file, but not its pixels.
            Paint::Image { .. } => false,
        }
    }
}

/// A gradient: colors along a line. Every tile shows the same.
#[derive(Clone, PartialEq, Debug)]
pub struct Gradient {
    /// Where the colors go.
    pub line: GradientLine,
    /// The colors in the order of their offsets, at least two.
    ///
    /// Between two stops the premultiplied, sRGB-encoded color changes evenly.
    /// Before the first stop and after the last one it stays the same.
    pub stops: Vec<GradientStop>,
}

/// Where the colors of a gradient go, in pixels from the top left of the tile.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GradientLine {
    /// Along the line between two different points.
    Linear {
        /// The point of offset 0.
        start: [f32; 2],
        /// The point of offset 1.
        end: [f32; 2],
    },
    /// From a center out to an ellipse.
    Radial {
        /// The point of offset 0.
        center: [f32; 2],
        /// The horizontal and vertical radius of the ellipse of offset 1, both
        /// more than 0.
        radii: [f32; 2],
    },
}

/// A color of a [`Gradient`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GradientStop {
    /// Where it is along the line: 0 at its start, 1 at its end.
    pub offset: f32,
    /// The color, as sRGB bytes with straight alpha.
    pub color: [u8; 4],
}

/// How an image is repeated, in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tiling {
    /// One of the tiles.
    pub tile: Rect,
    /// The gap between two tiles along x and along y, for the axes that
    /// repeat.
    pub spacing: (f32, f32),
    /// Whether the tiles repeat along x and along y. They then repeat without
    /// end in both directions.
    pub repeat: (bool, bool),
}

impl Tiling {
    /// The single tile `tile`.
    pub(super) fn once(tile: Rect) -> Tiling {
        Tiling {
            tile,
            spacing: (0.0, 0.0),
            repeat: (false, false),
        }
    }
}

/// Which text of an inline root an [`Item::Text`] paints.
///
/// An inline root has one text item for its own text, and one for each element
/// in it that is relatively positioned or fades, as those paint at a different
/// place in the order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct InlineKey {
    pub(crate) root: BoxId,
    /// The span of the element with a layer of its own, or 0 for the text of
    /// the root.
    pub(crate) layer: u32,
}

/// A clip: a rounded rectangle, together with the clip around it.
///
/// Where the overlap of a clip and the one around it is a rounded rectangle
/// itself, the two are merged into one. This is so for all rectangles in the
/// same space without round corners.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Clip {
    /// The rectangle, in pixels of its space.
    pub rect: Rect,
    /// Its corners.
    pub radii: Radii,
    /// Which of [`DisplayList::transforms`](super::DisplayList::transforms) it
    /// is in, if any.
    pub transform: Option<u32>,
    /// The clip around it, which clips too. It comes earlier in
    /// [`DisplayList::clips`](super::DisplayList::clips).
    pub parent: Option<u32>,
}

/// The bytes of a computed color, as items hold them.
pub(crate) fn bytes(color: Color) -> [u8; 4] {
    match color {
        Color::Rgba { r, g, b, a } => [r, g, b, a],
        // Computed colors are resolved, so this one paints nothing.
        Color::CurrentColor => [0; 4],
    }
}
