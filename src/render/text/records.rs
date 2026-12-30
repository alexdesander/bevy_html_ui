//! What the text shader reads for each block of text and each glyph.
//!
//! The layouts must match `shaders/text.wgsl`, which the assertions at the end
//! of this file guard.

use bytemuck::NoUninit;
use glam::{Mat2, Vec2};

/// Where a block of text goes on screen, and what clips it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, NoUninit)]
pub(crate) struct BlockRecord {
    /// The rows of the matrix from block space to clip space.
    pub(crate) matrix: [[f32; 4]; 4],
    /// The clip rectangle in block space: min.x, min.y, max.x, max.y.
    /// Extreme bounds clip nothing.
    pub(crate) clip_local: [f32; 4],
    /// The clip rectangle in pixels of the document: min.x, min.y, max.x,
    /// max.y. Extreme bounds clip nothing.
    pub(crate) clip_pixels: [f32; 4],
}

/// Bounds that clip nothing.
pub(crate) const NO_CLIP: [f32; 4] = [f32::MIN, f32::MIN, f32::MAX, f32::MAX];

impl BlockRecord {
    /// A block without clipping, in a document of `viewport` pixels.
    ///
    /// Block space, in pixels with y down, is transformed by `transform` and
    /// then moved by `translation`, in pixels of the document.
    pub(crate) fn screen(viewport: Vec2, translation: Vec2, transform: Mat2) -> Self {
        // Pixels to -1 to 1, y down. The shader turns them back into pixels.
        let scale = 2.0 / viewport;
        let (x_axis, y_axis) = (transform.x_axis * scale, transform.y_axis * scale);
        let offset = translation * scale - 1.0;
        Self {
            matrix: [
                [x_axis.x, y_axis.x, 0.0, offset.x],
                [x_axis.y, y_axis.y, 0.0, offset.y],
                [0.0; 4],
                [0.0, 0.0, 0.0, 1.0],
            ],
            clip_local: NO_CLIP,
            clip_pixels: NO_CLIP,
        }
    }
}

/// One quad of a glyph, of a layer of a color glyph, or of a rectangle.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, NoUninit)]
pub(crate) struct GlyphInstance {
    /// The color of a solid glyph or layer, premultiplied RGBA: linear with
    /// [`COLOR_LAYER`](Self::COLOR_LAYER), and otherwise sRGB-encoded.
    ///
    /// With a `paint` it is the color of the text. Its alpha fades the whole
    /// paint, and the stops of the paint with the color of the text take it.
    pub(crate) color: [f32; 4],
    /// The image of the em x axis in block space.
    pub(crate) x: [f32; 2],
    /// The image of the em y axis in block space.
    ///
    /// Em space has y up and block space y down, so an upright glyph of size
    /// `s` has `x = [s, 0]` and `y = [0, -s]`.
    pub(crate) y: [f32; 2],
    /// Where the em origin is in block space.
    pub(crate) origin: [f32; 2],
    /// The word offset of an outline or bitmap blob in the
    /// [`GlyphData`](crate::render::glyph::GlyphData).
    pub(crate) glyph: u32,
    /// The word offset of the paint blob that fills the outline, or 0 for the
    /// solid `color`.
    pub(crate) paint: u32,
    /// The index of its block in the document.
    pub(crate) block: u32,
    /// Bits of [`GlyphInstance::COLOR_LAYER`].
    pub(crate) flags: u32,
    /// The chain of clips that applies: one more than its word offset, or 0
    /// for none.
    pub(crate) clip: u32,
    pub(super) padding: u32,
}

impl GlyphInstance {
    /// Bit of [`flags`](Self::flags): the instance is a layer of a color glyph
    /// or a bitmap glyph, whose linear color the shader encodes.
    pub(crate) const COLOR_LAYER: u32 = 1;

    /// A glyph in a solid color, in block 0.
    #[inline]
    pub(crate) fn new(
        color: [f32; 4],
        x: [f32; 2],
        y: [f32; 2],
        origin: [f32; 2],
        glyph: u32,
    ) -> Self {
        Self {
            color,
            x,
            y,
            origin,
            glyph,
            paint: 0,
            block: 0,
            flags: 0,
            clip: 0,
            padding: 0,
        }
    }
}

const _: () = {
    use std::mem::offset_of;
    assert!(size_of::<BlockRecord>() == 96);
    assert!(offset_of!(BlockRecord, clip_local) == 64);
    assert!(offset_of!(BlockRecord, clip_pixels) == 80);
    assert!(size_of::<GlyphInstance>() == 64);
    assert!(offset_of!(GlyphInstance, color) == 0);
    assert!(offset_of!(GlyphInstance, x) == 16);
    assert!(offset_of!(GlyphInstance, y) == 24);
    assert!(offset_of!(GlyphInstance, origin) == 32);
    assert!(offset_of!(GlyphInstance, glyph) == 40);
    assert!(offset_of!(GlyphInstance, paint) == 44);
    assert!(offset_of!(GlyphInstance, block) == 48);
    assert!(offset_of!(GlyphInstance, flags) == 52);
    assert!(offset_of!(GlyphInstance, clip) == 56);
};
