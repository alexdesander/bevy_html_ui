//! Prepares glyphs for the text shader.
//!
//! A glyph is drawn from an outline, from the layers of a color glyph, or from
//! a bitmap. Each becomes one or more *blobs*, runs of `u32` words in one
//! buffer, [`GlyphData`], that the shader reads directly. Bitmaps are also
//! packed into the texture pages of an [`Atlas`].
//!
//! | Input | Function | Result |
//! | --- | --- | --- |
//! | glyf, CFF and CFF2 outlines | [`prepare_outline`] | an outline blob |
//! | COLR color glyphs | [`prepare_color`] | [`ColorLayer`]s: outline blobs with a transform and a fill, with a paint blob for each gradient |
//! | sbix and CBDT color bitmaps | [`prepare_bitmap`] | a cell in the atlas and a bitmap blob |
//!
//! | Module | What it holds |
//! | --- | --- |
//! | `format` | the binary format of the blobs |
//! | `data` | the buffer of blobs |
//! | `outline` | outlines to blobs, synthetic bold |
//! | `bands` | which curves a sample has to look at |
//! | `hint` | hinting of outlines |
//! | `color` | color glyphs to layers |
//! | `bitmap` | bitmaps: choosing, decoding and placing them |
//! | `atlas` | texture pages of bitmaps and their mip levels |
//! | `validate` | checks of every blob before the shader may read it |
//! | `reference` | for tests, what the shader computes, on the CPU |
//! | `font`, `color_math`, `error` | small shared parts |

mod atlas;
mod bands;
mod bitmap;
mod color;
mod color_math;
mod data;
mod error;
mod font;
mod format;
mod hint;
mod outline;
#[cfg(test)]
pub(crate) mod reference;
#[cfg(test)]
pub(crate) mod tests;
mod validate;

pub(crate) use atlas::{ATLAS_MIP_LEVELS, ATLAS_PAGE_SIZE, Atlas, AtlasUpload};
pub(crate) use bitmap::prepare_bitmap;
pub(crate) use color::{ColorLayer, Fill, prepare_color};
pub(crate) use color_math::srgb_to_linear;
pub(crate) use data::GlyphData;
pub(crate) use error::GlyphError;
pub(crate) use format::bounds;
pub(crate) use hint::{glyph_styles, hinting_instance, uses_own_hints};
pub(crate) use outline::{OutlineBuilder, SYNTHETIC_BOLD, prepare_outline};

#[cfg(test)]
pub(crate) use atlas::MAX_ATLAS_PAGES;
// What the tests of the encoder compare with the constants of the shaders.
#[cfg(test)]
pub(crate) use format::{
    BAND_COUNT_MASK, BAND_OFFSET_SHIFT, BITMAP, BITMAP_PAGE_SHIFT, EXTEND_REFLECT, EXTEND_REPEAT,
    HEADER_WORDS, HORIZONTAL_BANDS_SHIFT, MAX_BANDS, MAX_CURVES_PER_BAND, MAX_STOPS,
    PAINT_EXTEND_SHIFT, PAINT_HEADER_WORDS, PAINT_RADIAL, PAINT_STOP_WORDS, PAINT_STOPS_SHIFT,
    PAINT_SWEEP, VERTICAL_BANDS_SHIFT,
};
