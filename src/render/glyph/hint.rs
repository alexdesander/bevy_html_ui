//! Hinting: fits outlines to the pixel grid at one size.
//!
//! [`hinting_instance`] sets up hinting for a font at a size, and
//! [`prepare_outline`](super::prepare_outline) takes the instance. The hints
//! are those of the font, or those that the autohinter makes up for a font
//! without ([`uses_own_hints`] tells which suit a font).
//!
//! The hinting is light, as FreeType's light hinting is. It moves points
//! vertically only:
//!
//! - Flat bottoms and tops (baseline, x-height, cap height) land on whole
//!   pixels. Interior edges, such as crossbars, may stay between them.
//! - x keeps its unhinted value within 1/64 pixel at that size, or 2/64 for
//!   CFF, because skrifa hints in 26.6 fixed point. Advances are untouched.
//! - Fonts that the TrueType interpreter treats as relying on their hints,
//!   some CJK fonts, are the exception. Their hints move x on purpose.

use skrifa::{
    FontRef,
    instance::{LocationRef, NormalizedCoord, Size},
    outline::{Engine, GlyphStyles, HintingInstance, HintingOptions, SmoothMode, Target},
};

use super::{GlyphError, font::outline_glyphs};

/// Whether the font hints its outlines itself.
///
/// It is always true for CFF and CFF2, true for glyf when it has hinting
/// programs, and false for a font without outlines. If it is true, the font's
/// own hints suit it best, and otherwise the autohinter does.
pub(crate) fn uses_own_hints(font: &FontRef) -> bool {
    outline_glyphs(font).is_some_and(|outlines| outlines.prefer_interpreter())
}

/// The autohinter's data about the glyphs of a font.
///
/// It is computed once per font and passed to [`hinting_instance`] for each
/// of its instances.
///
/// # Errors
/// [`GlyphError::NoOutlines`] when the font has no outlines.
pub(crate) fn glyph_styles(font: &FontRef) -> Result<GlyphStyles, GlyphError> {
    let outlines = outline_glyphs(font).ok_or(GlyphError::NoOutlines)?;
    Ok(GlyphStyles::new(&outlines))
}

/// Sets up hinting for the font at `ppem` pixels per em and the normalized
/// variation `coords`.
///
/// It uses the font's own hints if `styles` is `None`, and otherwise the
/// autohinter with these [`glyph_styles`] of the font.
///
/// # Errors
/// - [`GlyphError::InvalidSize`] when `ppem` is 0.
/// - [`GlyphError::NoOutlines`] when the font has no outlines.
/// - [`GlyphError::Font`] when hinting cannot be set up, as when the hinting
///   programs of the font fail.
pub(crate) fn hinting_instance(
    font: &FontRef,
    ppem: u8,
    coords: &[NormalizedCoord],
    styles: Option<&GlyphStyles>,
) -> Result<HintingInstance, GlyphError> {
    if ppem == 0 {
        return Err(GlyphError::InvalidSize);
    }
    let outlines = outline_glyphs(font).ok_or(GlyphError::NoOutlines)?;
    let engine = match styles {
        None => Engine::Interpreter,
        Some(styles) => Engine::Auto(Some(styles.clone())),
    };
    let options = HintingOptions {
        engine,
        target: Target::Smooth {
            mode: SmoothMode::Light,
            symmetric_rendering: true,
            preserve_linear_metrics: true,
        },
    };
    HintingInstance::new(
        &outlines,
        Size::new(f32::from(ppem)),
        LocationRef::new(coords),
        options,
    )
    .map_err(GlyphError::Font)
}
