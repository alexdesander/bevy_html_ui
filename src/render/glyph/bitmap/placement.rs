//! What the image of a strike covers.

use skrifa::{
    FontRef,
    bitmap::{BitmapGlyph, Origin},
};

use super::MAX_BITMAP_SIZE;
use crate::render::glyph::{GlyphError, font::units_per_em, outline::in_range};

/// The largest ppem that a strike may claim.
const MAX_BITMAP_PPEM: f32 = 4096.0;

/// The rectangle that an image of `width` × `height` texels covers in em, y
/// up: min.x, min.y, max.x, max.y.
///
/// It follows from the bearings, the origin and the ppem of the strike.
///
/// # Errors
/// If the image is empty or too large, or the strike has a ppem or a
/// placement that makes no sense.
pub(super) fn placement(
    font: &FontRef,
    bitmap: &BitmapGlyph,
    width: u32,
    height: u32,
) -> Result<[f32; 4], GlyphError> {
    let refuse = |reason| Err(GlyphError::Bitmap(reason));
    if width == 0 || height == 0 {
        return refuse("the image is empty");
    }
    if width > MAX_BITMAP_SIZE || height > MAX_BITMAP_SIZE {
        return refuse("the image is too large");
    }
    let (ppem_x, ppem_y) = (bitmap.ppem_x, bitmap.ppem_y);
    let sane = 1.0..=MAX_BITMAP_PPEM;
    if !(sane.contains(&ppem_x) && sane.contains(&ppem_y)) {
        return refuse("the strike's ppem is out of range");
    }

    // The outer bearings are in font units, which only matter when there are
    // any.
    let mut outer = [bitmap.bearing_x, bitmap.bearing_y];
    if outer != [0.0; 2] {
        let Ok(units_per_em) = units_per_em(font) else {
            return refuse("the font has no units per em");
        };
        outer = outer.map(|bearing| bearing / f32::from(units_per_em));
    }
    let left = outer[0] + bitmap.inner_bearing_x / ppem_x;
    let edge = outer[1] + bitmap.inner_bearing_y / ppem_y;
    let (size_x, size_y) = (width as f32 / ppem_x, height as f32 / ppem_y);
    let (bottom, top) = match bitmap.placement_origin {
        Origin::BottomLeft => (edge, edge + size_y),
        Origin::TopLeft => (edge - size_y, edge),
    };
    let right = left + size_x;
    let rectangle = [left, bottom, right, top];
    if !rectangle.iter().all(|&value| in_range(value)) {
        return refuse("the image is placed too far from the origin");
    }
    if !(left < right && bottom < top) {
        return refuse("the image has no area in em");
    }
    Ok(rectangle)
}
