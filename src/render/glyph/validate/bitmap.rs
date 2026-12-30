//! The rules of bitmap blobs.

use super::{invalid, is_ordered};
use crate::render::glyph::{
    GlyphError,
    atlas::MAX_ATLAS_PAGES,
    format::{BITMAP, BITMAP_BLOB_WORDS, BITMAP_PAGE_SHIFT, MAX_COORDINATE, bounds},
};

/// Validates a bitmap blob and returns its length in words.
///
/// The page must exist, the rectangle must be finite and within
/// ±[`MAX_COORDINATE`] em, and the transform must map it upright into the
/// atlas page.
pub(in crate::render::glyph) fn bitmap_length(blob: &[u32]) -> Result<usize, GlyphError> {
    let Some(blob) = blob.get(..BITMAP_BLOB_WORDS) else {
        return invalid("the bitmap blob is too short");
    };
    if blob[0] & BITMAP == 0 {
        return invalid("the blob is not a bitmap");
    }
    if blob[0] & ((1 << BITMAP_PAGE_SHIFT) - 1) != BITMAP {
        return invalid("reserved flag bits are set");
    }
    if blob[0] >> BITMAP_PAGE_SHIFT >= MAX_ATLAS_PAGES {
        return invalid("the atlas page is beyond the limit");
    }
    if blob[1] != 0 {
        return invalid("word 1 of a bitmap blob is not zero");
    }

    let [min_x, min_y, max_x, max_y] = bounds(blob);
    for (min, max) in [(min_x, max_x), (min_y, max_y)] {
        if !is_ordered(min, max) {
            return invalid("the bounds are not finite and ordered");
        }
        if min < -MAX_COORDINATE || max > MAX_COORDINATE {
            return invalid("the bounds are out of range");
        }
    }

    let [scale_x, scale_y, offset_x, offset_y] =
        [6, 7, 8, 9].map(|index| f32::from_bits(blob[index]));
    if !(scale_x.is_finite() && scale_x > 0.0 && scale_y.is_finite() && scale_y < 0.0) {
        return invalid("the atlas scale is not finite with x positive and y negative");
    }
    if !(offset_x.is_finite() && offset_y.is_finite()) {
        return invalid("the atlas offset is not finite");
    }
    let edges = [
        min_x * scale_x + offset_x,
        max_x * scale_x + offset_x,
        max_y * scale_y + offset_y,
        min_y * scale_y + offset_y,
    ];
    if !edges.iter().all(|edge| (0.0..=1.0).contains(edge)) {
        return invalid("the rectangle maps outside the atlas page");
    }
    Ok(BITMAP_BLOB_WORDS)
}
