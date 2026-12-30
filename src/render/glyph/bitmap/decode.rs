//! Decodes the images of strikes to RGBA, premultiplied in linear light and
//! then sRGB-encoded, as the atlas stores them.

use png::Limits;

use super::MAX_BITMAP_SIZE;
use crate::render::{
    glyph::{
        GlyphError,
        color_math::{linear_to_srgb, srgb_to_linear},
    },
    png::{Samples, SamplesError, decoder},
};

/// The most bytes that the image of a glyph may take while it is chosen and
/// decoded, whatever the font holds.
///
/// It covers the decoded image (at most [`MAX_BITMAP_SIZE`]² RGBA texels, held
/// once), the chunks that the PNG decoder keeps ([`PNG_CHUNK_BUDGET`]), and
/// the state of the decoder, which the size limit bounds. At worst, 740 KB
/// were measured. Packing into the atlas comes after and is not counted.
const BITMAP_DECODE_BUDGET: usize = 1 << 20;

/// The most bytes that the PNG decoder may reserve for one row and the chunks
/// that it cannot skip (PLTE, tRNS and eXIf).
///
/// Its buffer for chunks doubles, so an eXIf chunk over about 32 KiB makes the
/// image malformed.
const PNG_CHUNK_BUDGET: usize = 64 << 10;

const _: () =
    assert!(PNG_CHUNK_BUDGET + 4 * (MAX_BITMAP_SIZE as usize).pow(2) <= BITMAP_DECODE_BUDGET);

const PNG_LIMITS: Limits = Limits {
    bytes: PNG_CHUNK_BUDGET,
};

/// The size that the header of a PNG gives, without decoding the image.
pub(super) fn png_size(bytes: &[u8]) -> Result<(u32, u32), GlyphError> {
    decoder(bytes, PNG_LIMITS)
        .read_header_info()
        .map(|info| info.size())
        .map_err(|_| GlyphError::Bitmap("the PNG header is malformed"))
}

/// Decodes a PNG, whose size must have been checked.
pub(super) fn decode_png(bytes: &[u8]) -> Result<Vec<u8>, GlyphError> {
    let malformed = GlyphError::Bitmap("the PNG is malformed");
    let Ok(reader) = decoder(bytes, PNG_LIMITS).read_info() else {
        return Err(malformed);
    };
    match Samples::read(reader) {
        Ok(samples) => Ok(samples.map_rgba(premultiply)),
        Err(SamplesError::Malformed(_)) => Err(malformed),
        Err(SamplesError::Layout(reason)) => Err(GlyphError::Bitmap(reason)),
    }
}

/// Converts an image of CBDT, whose BGRA texels are premultiplied in
/// sRGB-encoded values.
pub(super) fn convert_bgra(bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, GlyphError> {
    let length = width as usize * height as usize * 4;
    let Some(bytes) = bytes.get(..length) else {
        return Err(GlyphError::Bitmap("the BGRA image is truncated"));
    };
    let mut rgba = Vec::with_capacity(length);
    for &[blue, green, red, alpha] in bytes.as_chunks::<4>().0 {
        let straight = [red, green, blue].map(|value| {
            if alpha == 0 {
                0
            } else {
                (u32::from(value) * 255 / u32::from(alpha)).min(255) as u8
            }
        });
        let [red, green, blue] = straight;
        rgba.extend(premultiply([red, green, blue, alpha]));
    }
    Ok(rgba)
}

/// Premultiplies a texel with straight alpha in linear light. Both are
/// sRGB-encoded.
pub(super) fn premultiply([red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
    // Most texels are clear or opaque, which the conversion zeroes or leaves.
    match alpha {
        0 => [0; 4],
        255 => [red, green, blue, alpha],
        _ => {
            let opacity = f32::from(alpha) / 255.0;
            let channel = |value: u8| linear_to_srgb(srgb_to_linear(value) * opacity);
            [channel(red), channel(green), channel(blue), alpha]
        }
    }
}
