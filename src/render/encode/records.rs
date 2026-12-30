//! The entries of the arrays that the quad shader reads. Their layouts have to
//! match the structs in `shaders/ui.wgsl`.
//!
//! The entries of text are in [`render::text`](crate::render::text).

use bytemuck::NoUninit;

use super::edges::{Edges, edges};
use crate::{Rect, paint::Radii};

/// A rectangle and what paints it.
///
/// Coordinates are in pixels of the space of the quad. Corners go top left,
/// top right, bottom right, bottom left. Sides go top, right, bottom, left.
///
/// What only some kinds of quads need is in the words of
/// [`Encoded::data`](super::Encoded::data). The module [`data`](super::data)
/// describes them.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, NoUninit)]
pub(crate) struct QuadInstance {
    pub(crate) rect: Edges,
    /// The horizontal radius of each corner.
    pub(crate) radii_x: [f32; 4],
    /// The vertical radius of each corner.
    pub(crate) radii_y: [f32; 4],
    /// The color, as premultiplied sRGB-encoded RGBA. For a quad that takes
    /// its colors from elsewhere, only the alpha counts, and fades it.
    pub(crate) color: [f32; 4],
    /// The index of the clip in [`Encoded::clips`](super::Encoded::clips), or
    /// [`UNCLIPPED`](Self::UNCLIPPED).
    pub(crate) clip: u32,
    /// The kind of the quad, as the bits below. No bits are a plain fill.
    pub(crate) flags: u32,
    /// The index of its first word in [`Encoded::data`](super::Encoded::data).
    /// Only a quad with flags has words.
    pub(crate) data: u32,
    /// The index of the transform in
    /// [`Encoded::transforms`](super::Encoded::transforms), or
    /// [`UNTRANSFORMED`](Self::UNTRANSFORMED).
    pub(crate) transform: u32,
}

impl QuadInstance {
    /// A border: the shape without the part inside of its widths.
    pub(crate) const BORDER: u32 = 1;
    /// Tiles of the color, a gradient or an image, with nothing between them.
    pub(crate) const TILED: u32 = 2;
    /// With [`TILED`](Self::TILED): the tiles show a linear gradient.
    pub(crate) const LINEAR: u32 = 4;
    /// With [`TILED`](Self::TILED): the tiles show a radial gradient.
    pub(crate) const RADIAL: u32 = 8;
    /// With [`TILED`](Self::TILED): the tiles show an image file.
    pub(crate) const FILE: u32 = 16;
    /// With [`FILE`](Self::FILE): the pixels of the image keep hard edges.
    pub(crate) const PIXELATED: u32 = 32;
    /// With [`FILE`](Self::FILE): a tile shows only a part of the image.
    pub(crate) const SLICED: u32 = 64;
    /// A shadow that is blurred or cut.
    pub(crate) const SHADOW: u32 = 128;
    /// With [`SHADOW`](Self::SHADOW): the shadow is inside of the box, and the
    /// shape that casts it is a hole.
    pub(crate) const INSET: u32 = 256;
    /// The picture of a group.
    pub(crate) const GROUP: u32 = 512;

    /// The [`clip`](Self::clip) of a quad without one.
    pub(crate) const UNCLIPPED: u32 = u32::MAX;
    /// The [`transform`](Self::transform) of a quad without one.
    pub(crate) const UNTRANSFORMED: u32 = u32::MAX;

    /// A plain fill of `shape`. A caller that wants another kind of quad sets
    /// its flags and words.
    #[inline]
    pub(super) fn fill(
        shape: Shape,
        color: [f32; 4],
        clip: Option<u32>,
        transform: Option<u32>,
    ) -> Self {
        QuadInstance {
            rect: shape.rect,
            radii_x: shape.radii_x,
            radii_y: shape.radii_y,
            color,
            clip: clip.unwrap_or(QuadInstance::UNCLIPPED),
            flags: 0,
            data: 0,
            transform: transform.unwrap_or(QuadInstance::UNTRANSFORMED),
        }
    }
}

const _: () = {
    use std::mem::offset_of;
    assert!(size_of::<QuadInstance>() == 80);
    assert!(offset_of!(QuadInstance, radii_x) == 16);
    assert!(offset_of!(QuadInstance, radii_y) == 32);
    assert!(offset_of!(QuadInstance, color) == 48);
    assert!(offset_of!(QuadInstance, clip) == 64);
    assert!(offset_of!(QuadInstance, flags) == 68);
    assert!(offset_of!(QuadInstance, data) == 72);
    assert!(offset_of!(QuadInstance, transform) == 76);
};

/// A rounded rectangle in the form that the shaders take.
#[derive(Clone, Copy)]
pub(super) struct Shape {
    pub(super) rect: Edges,
    pub(super) radii_x: [f32; 4],
    pub(super) radii_y: [f32; 4],
}

impl Shape {
    pub(super) fn new(rect: Rect, radii: &Radii) -> Self {
        let along = |axis: usize| {
            [
                radii.top_left[axis],
                radii.top_right[axis],
                radii.bottom_right[axis],
                radii.bottom_left[axis],
            ]
        };
        Self {
            rect: edges(rect),
            radii_x: along(0),
            radii_y: along(1),
        }
    }
}

/// A clip together with all clips around it.
///
/// A clip that is a rectangle of whole pixels is cheap: the shader compares
/// coordinates. Any other clip has round corners or a transform, and is a link
/// of a chain.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, NoUninit)]
pub(crate) struct ClipRecord {
    /// The overlap of the clips that are rectangles of whole pixels, in pixels
    /// of the document.
    pub(crate) rect: Edges,
    /// The innermost of the other clips: one more than the index of its first
    /// word in [`Encoded::data`](super::Encoded::data), or 0 if there is none.
    pub(crate) chain: u32,
    padding: [u32; 3],
}

impl ClipRecord {
    /// A clip that lets everything through.
    pub(super) const NONE: ClipRecord =
        ClipRecord::new([f32::MIN, f32::MIN, f32::MAX, f32::MAX], 0);

    pub(crate) const fn new(rect: Edges, chain: u32) -> Self {
        Self {
            rect,
            chain,
            padding: [0; 3],
        }
    }
}

/// A transform and its inverse. Each is the two columns of its matrix and then
/// its translation.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, NoUninit)]
pub(crate) struct TransformRecord {
    /// Maps pixels of the space to pixels of the document.
    pub(crate) forward: [f32; 6],
    /// Maps pixels of the document to pixels of the space.
    pub(crate) inverse: [f32; 6],
}

const _: () = {
    use std::mem::offset_of;
    assert!(size_of::<ClipRecord>() == 32);
    assert!(offset_of!(ClipRecord, chain) == 16);
    assert!(size_of::<TransformRecord>() == 48);
    assert!(offset_of!(TransformRecord, inverse) == 24);
};
