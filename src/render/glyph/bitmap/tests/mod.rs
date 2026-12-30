mod decode;
mod pixels;
mod placement;
mod strikes;

use skrifa::{FontRef, GlyphId, raw::TableProvider};

use super::prepare_bitmap;
use crate::render::glyph::{
    Atlas, AtlasUpload, GlyphData, GlyphError, bounds,
    tests::{SBIX_HAND, assert_near, encode_png, hand_png, png_claiming, sbix_font},
};

/// U+2662 in the CBDT test font, which has it in strikes of 16, 64 and 128
/// ppem.
pub(super) const CBDT_DIAMOND: u32 = 2;

/// What the hand covers at 64 ppem, placed (-8, 8) pixels from the origin.
pub(super) const AT_64: [f32; 4] = [-0.125, 0.125, 1.875, 2.125];

/// Prepares `glyph` of `font` into a fresh atlas and data.
///
/// Returns the result, the blob, and the upload of mip level 0.
pub(super) fn prepare(
    font: &[u8],
    glyph: u32,
) -> (
    Result<Option<u32>, GlyphError>,
    Vec<u32>,
    Option<AtlasUpload>,
) {
    let font = FontRef::new(font).unwrap();
    let (mut atlas, mut data) = (Atlas::default(), GlyphData::new());
    let result = prepare_bitmap(&font, GlyphId::new(glyph), &mut atlas, &mut data);
    let blob = match result {
        Ok(Some(offset)) => data.blob(offset).to_vec(),
        _ => Vec::new(),
    };
    (result, blob, atlas.drain_uploads().next())
}

#[track_caller]
pub(super) fn assert_bounds(blob: &[u32], expected: [f32; 4]) {
    assert_near(&bounds(blob), &expected, 1e-6, "bounds");
}

/// The PNG of the hand, the same file with a header that claims 300 × 128
/// texels, and its first half.
pub(super) fn hand_pngs() -> [&'static [u8]; 3] {
    let png = hand_png();
    [
        png,
        png_claiming(png, 300, 128).leak(),
        &png[..png.len() / 2],
    ]
}

/// Asserts that the strike whose image covers `expected` is chosen from
/// `strikes` of the hand.
#[track_caller]
pub(super) fn assert_chosen(strikes: &[(u16, [i16; 2], &[u8])], expected: [f32; 4]) {
    let (result, blob, _) = prepare(sbix_font(strikes), SBIX_HAND);
    let case = format!("{strikes:?}");
    result.unwrap_or_else(|error| panic!("{case}: {error}"));
    assert_near(&bounds(&blob), &expected, 1e-6, &case);
}

/// Asserts that preparing the hand from `font` fails with `reason`.
#[track_caller]
pub(super) fn refused(font: &[u8], reason: &str, case: &str) {
    match prepare(font, SBIX_HAND) {
        (Err(GlyphError::Bitmap(actual)), _, None) => assert_eq!(actual, reason, "{case}"),
        (other, ..) => panic!("{case}: expected {reason:?}, got {other:?}"),
    }
}

/// An RGBA PNG of `size` whose texels differ in color and alpha.
pub(super) fn rgba_png(size: [u32; 2], interlaced: bool) -> Vec<u8> {
    let texel = |x: u32, y: u32| vec![x as u16 % 256, y as u16 % 256, 200, (x + y) as u16 % 256];
    encode_png(size, 6, 8, interlaced, &texel, &[])
}

/// Where the CBDT test font has each of its index subtables: the offset of the
/// record of its strike, and the offset of its header.
pub(super) fn cbdt_subtables() -> Vec<(usize, usize)> {
    let bytes = font_test_data::CBDT;
    let font = FontRef::new(bytes).unwrap();
    let cblc =
        font.cblc().unwrap().offset_data().as_bytes().as_ptr() as usize - bytes.as_ptr() as usize;
    let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let mut subtables = Vec::new();
    for size in 0..word(cblc + 4) {
        let record = cblc + 8 + 48 * size;
        let array = cblc + word(record);
        for subtable in 0..word(record + 8) {
            subtables.push((record, array + word(array + 8 * subtable + 4)));
        }
    }
    subtables
}
