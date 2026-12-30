//! The rules of paint blobs.

use super::invalid;
use crate::render::glyph::{
    GlyphError,
    format::{
        EXTEND_REFLECT, MAX_STOPS, PAINT_HEADER_WORDS, PAINT_LINEAR, PAINT_MASK_WORD,
        PAINT_STOP_WORDS, PAINT_SWEEP, PaintHeader,
    },
};

/// Validates a paint blob and returns its length in words.
pub(in crate::render::glyph) fn paint_length(blob: &[u32]) -> Result<usize, GlyphError> {
    let Some(words) = blob.get(..PAINT_HEADER_WORDS) else {
        return invalid("the paint blob is shorter than its header");
    };
    let header = PaintHeader::from_word(words[0]);
    if words[0] >> 16 != 0 {
        return invalid("reserved paint bits are set");
    }
    if !(PAINT_LINEAR..=PAINT_SWEEP).contains(&header.kind) {
        return invalid("the paint kind is unknown");
    }
    if header.extend > EXTEND_REFLECT {
        return invalid("the extend mode is unknown");
    }
    if !(2..=MAX_STOPS).contains(&header.stops) {
        return invalid("the stop count is outside 2 to the limit");
    }
    let affine_and_parameters = &words[1..PAINT_MASK_WORD];
    if !affine_and_parameters
        .iter()
        .all(|&word| f32::from_bits(word).is_finite())
    {
        return invalid("the affine or the parameters are not finite");
    }
    // With 32 stops every bit of the mask names one.
    let mask = words[PAINT_MASK_WORD];
    if mask.checked_shr(header.stops as u32).unwrap_or(0) != 0 {
        return invalid("the color mask names stops that do not exist");
    }

    let length = PAINT_HEADER_WORDS + header.stops * PAINT_STOP_WORDS;
    let Some(stops) = blob.get(PAINT_HEADER_WORDS..length) else {
        return invalid("the paint blob is shorter than its stops");
    };
    let mut previous = 0.0;
    let (stops, _) = stops.as_chunks::<PAINT_STOP_WORDS>();
    for &[offset, ref color @ ..] in stops {
        let offset = f32::from_bits(offset);
        if !(offset >= previous && offset <= 1.0) {
            return invalid("the stop offsets are not ascending in [0, 1]");
        }
        previous = offset;
        if !color
            .iter()
            .all(|&word| (0.0..=1.0).contains(&f32::from_bits(word)))
        {
            return invalid("a stop color is outside [0, 1]");
        }
    }
    Ok(length)
}
