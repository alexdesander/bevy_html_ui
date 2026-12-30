//! Turns an outline into an outline blob.
//!
//! [`prepare_outline`] lets the font draw a glyph into an [`OutlineBuilder`].
//! When the outline is complete, it goes through these steps:
//!
//! | File | Step |
//! | --- | --- |
//! | `builder` | receives lines and curves, turns cubic curves into quadratic ones, checks the limits |
//! | `contours` | holds the points of the contours |
//! | `embolden` | moves the edges outwards for synthetic bold |
//! | `quantize` | rounds the points to 16-bit units |
//! | `blob` | sorts the curves into bands and writes the blob |

mod blob;
mod builder;
mod contours;
mod embolden;
mod quantize;
#[cfg(test)]
mod tests;

pub(crate) use builder::OutlineBuilder;
pub(super) use builder::{MAX_QUADRATICS_PER_CUBIC, in_range, polygons};

use skrifa::{
    FontRef, GlyphId,
    instance::{LocationRef, NormalizedCoord, Size},
    outline::{DrawError, DrawSettings, HintingInstance},
};

use super::{
    GlyphData, GlyphError,
    font::{outline_glyphs, units_per_em},
};

/// How much synthetic bold widens the strokes of a glyph, in em.
///
/// The outline grows by this in width and height, half on each side, as with
/// FreeType's synthetic bold (`FT_GlyphSlot_Embolden`). A hinted outline
/// grows in width only.
pub(crate) const SYNTHETIC_BOLD: f32 = 1.0 / 24.0;

/// An outline blob that was appended to the [`GlyphData`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Outline {
    /// The word offset of the blob.
    pub(crate) offset: u32,
    /// Whether the outline was emboldened.
    ///
    /// It is the plain outline when no amount was asked for, or when the
    /// emboldened outline was unusable.
    pub(crate) emboldened: bool,
}

/// Prepares the outline of `glyph` at the normalized variation `coords`:
/// draws it into `builder`, scaled to em, and appends the blob to `data`.
///
/// Returns `None` when there is nothing to draw, as for a space.
///
/// # Hinting
///
/// Without `hinting` the outline is drawn unhinted. With a
/// [`hinting_instance`](super::hinting_instance) it is hinted at the size of
/// the instance and scaled back to em. `font` and `coords` must then be those
/// of the instance. The module `hint` describes the effect.
///
/// # Synthetic bold
///
/// `embolden` makes the outline that much wider and taller, in em, half on
/// each side: [`SYNTHETIC_BOLD`], or 0 for none. A hinted outline only grows
/// wider, so that its bottoms and tops stay on the pixel grid. An amount that
/// is not finite and positive counts as none. An emboldened outline that is
/// degenerate or beyond the limits is drawn plain, which
/// [`Outline::emboldened`] tells.
///
/// # Errors
/// - [`GlyphError::NoOutlines`] when the font has no outline table at all.
/// - When the font cannot draw the glyph, or cannot hint it. After a hinting
///   failure the caller can still draw the unhinted outline.
/// - When the glyph is beyond one of the limits.
pub(crate) fn prepare_outline(
    font: &FontRef,
    glyph: GlyphId,
    coords: &[NormalizedCoord],
    hinting: Option<&HintingInstance>,
    embolden: f32,
    builder: &mut OutlineBuilder,
    data: &mut GlyphData,
) -> Result<Option<Outline>, GlyphError> {
    builder.clear();
    let units_per_em = units_per_em(font)?;
    let outline = outline_glyphs(font)
        .ok_or(GlyphError::NoOutlines)?
        .get(glyph)
        .ok_or(GlyphError::Font(DrawError::GlyphNotFound(glyph)))?;
    let (settings, pen_units_per_em, embolden) = match hinting {
        None => (
            DrawSettings::unhinted(Size::unscaled(), LocationRef::new(coords)),
            f32::from(units_per_em),
            [embolden; 2],
        ),
        Some(instance) => (
            DrawSettings::hinted(instance, false),
            // An unscaled instance draws in font units.
            instance.size().ppem().unwrap_or(f32::from(units_per_em)),
            [embolden, 0.0],
        ),
    };
    builder.scale = 1.0 / pen_units_per_em;
    if let Err(error) = outline.draw(settings, builder) {
        builder.clear();
        return Err(GlyphError::Font(error));
    }
    builder.finish_emboldened(data, embolden)
}
