//! What the other files read from a font, whatever draws the glyph.

use skrifa::{
    FontRef, OutlineGlyphCollection,
    outline::{DrawError, OutlineGlyphFormat},
    raw::TableProvider,
};

use super::GlyphError;

/// The outlines of the font: glyf, CFF or CFF2.
///
/// VARC is left out, because skrifa's reader for it allocates as much memory
/// as a malformed font asks for.
pub(super) fn outline_glyphs<'a>(font: &FontRef<'a>) -> Option<OutlineGlyphCollection<'a>> {
    [
        OutlineGlyphFormat::Glyf,
        OutlineGlyphFormat::Cff,
        OutlineGlyphFormat::Cff2,
    ]
    .into_iter()
    .find_map(|format| OutlineGlyphCollection::with_format(font, format))
}

/// The units per em of the font.
///
/// # Errors
/// If the font does not say or says 0, which makes it impossible to draw.
pub(super) fn units_per_em(font: &FontRef) -> Result<u16, GlyphError> {
    match font.head().map(|head| head.units_per_em()) {
        Ok(units_per_em) if units_per_em != 0 => Ok(units_per_em),
        _ => Err(GlyphError::Font(DrawError::Malformed)),
    }
}
