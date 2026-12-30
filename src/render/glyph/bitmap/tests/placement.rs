//! Where images are placed, and which are refused.

use skrifa::{FontRef, GlyphId};

use super::{AT_64, CBDT_DIAMOND, assert_bounds, assert_chosen, prepare, refused, rgba_png};
use crate::render::glyph::{
    ATLAS_PAGE_SIZE, Atlas, GlyphData, GlyphError, MAX_ATLAS_PAGES,
    bitmap::{MAX_BITMAP_SIZE, prepare_bitmap},
    bounds,
    tests::{SBIX_HAND, assert_near, hand_png, png_claiming, sbix_font},
    validate::validate,
};

#[test]
fn the_largest_cbdt_strike_is_placed_by_its_bearings() {
    let (result, blob, upload) = prepare(font_test_data::CBDT, CBDT_DIAMOND);
    result.unwrap().unwrap();
    validate(&blob).unwrap();
    // The 128 ppem strike: 78 × 103 texels, its top-left corner (12, 103)
    // pixels from the origin.
    assert_bounds(&blob, [12.0 / 128.0, 0.0, 90.0 / 128.0, 103.0 / 128.0]);
    let upload = upload.unwrap();
    assert_eq!((upload.page, upload.x, upload.y), (0, 8, 8));
    assert_eq!((upload.width, upload.height), (80, 104));
    // The rectangle's top-left and bottom-right corners map onto the image's.
    let float = |index: usize| f32::from_bits(blob[index]);
    let uv = |em: [f32; 2]| [em[0] * float(6) + float(8), em[1] * float(7) + float(9)];
    let page = ATLAS_PAGE_SIZE as f32;
    let [min_x, min_y, max_x, max_y] = bounds(&blob);
    let corners = [uv([min_x, max_y]), uv([max_x, min_y])];
    assert_near(
        corners.as_flattened(),
        &[8.0 / page, 8.0 / page, 86.0 / page, 111.0 / page],
        1e-6,
        "corners",
    );
}

#[test]
fn an_sbix_image_is_placed_from_its_bottom_left_corner() {
    let (result, blob, upload) = prepare(font_test_data::NOTO_HANDWRITING_SBIX, SBIX_HAND);
    result.unwrap().unwrap();
    // 128 × 128 at 109 ppem, its bottom-left corner (4, -27) pixels from
    // the origin; the glyph has no outline, so no outer bearings.
    assert_bounds(
        &blob,
        [4.0 / 109.0, -27.0 / 109.0, 132.0 / 109.0, 101.0 / 109.0],
    );
    let upload = upload.unwrap();
    assert_eq!((upload.width, upload.height), (128, 128));
}

#[test]
fn images_of_one_texel_and_of_the_size_limit_are_used() {
    for (size, interlaced) in [
        (1, false),
        (1, true),
        (MAX_BITMAP_SIZE, false),
        (MAX_BITMAP_SIZE, true),
    ] {
        let png = rgba_png([size, size], interlaced);
        let (result, blob, upload) = prepare(sbix_font(&[(109, [4, -27], &png)]), SBIX_HAND);
        result.unwrap().unwrap();
        let edge = size as f32 / 109.0;
        let (left, bottom) = (4.0 / 109.0, -27.0 / 109.0);
        assert_bounds(&blob, [left, bottom, left + edge, bottom + edge]);
        let upload = upload.unwrap();
        let cell = size.next_multiple_of(8);
        assert_eq!((upload.width, upload.height), (cell, cell));
        // The last texel of the image: (size - 1, size - 1).
        let last = (size - 1) as usize;
        let at = (last * cell as usize + last) * 4;
        let alpha = (2 * last % 256) as u8;
        assert_eq!(upload.pixels[at + 3], alpha, "{size}");
    }
}

#[test]
fn unusable_images_and_placements_are_refused() {
    let png = hand_png();
    let signature = [&png[..1], b"Q", &png[2..]].concat();
    let ppem = "the strike's ppem is out of range";
    let far = "the image is placed too far from the origin";
    // Name, ppem, origin, PNG and reason.
    type Case<'a> = (&'a str, u16, [i16; 2], &'a [u8], &'a str);
    let cases: [Case; 11] = [
        (
            "truncated",
            109,
            [4, -27],
            &png[..png.len() / 2],
            "the PNG is malformed",
        ),
        (
            "bad signature",
            109,
            [4, -27],
            &signature,
            "the PNG header is malformed",
        ),
        // Neither decoded nor allocated: the header is checked first.
        (
            "huge",
            109,
            [4, -27],
            &png_claiming(png, 100_000, 100_000),
            "the image is too large",
        ),
        (
            "one over",
            109,
            [4, -27],
            &png_claiming(png, 257, 128),
            "the image is too large",
        ),
        (
            "empty",
            109,
            [4, -27],
            &png_claiming(png, 0, 128),
            "the PNG header is malformed",
        ),
        // A header that disagrees with the image data.
        (
            "taller",
            109,
            [4, -27],
            &png_claiming(png, 128, 200),
            "the PNG is malformed",
        ),
        ("ppem 0", 0, [4, -27], png, ppem),
        ("ppem 5000", 5000, [4, -27], png, ppem),
        // 128 texels at 1 ppem are 128 em.
        ("ppem 1", 1, [0, 0], png, far),
        ("far right", 109, [i16::MAX, 0], png, far),
        ("far down", 109, [0, i16::MIN], png, far),
    ];
    for (case, ppem, origin, png, reason) in cases {
        refused(sbix_font(&[(ppem, origin, png)]), reason, case);
    }
    // Sane values in the same font are fine.
    assert_chosen(&[(64, [-8, 8], png)], AT_64);
}

#[test]
fn a_full_atlas_is_an_error() {
    let font = FontRef::new(font_test_data::CBDT).unwrap();
    let (mut atlas, mut data) = (Atlas::default(), GlyphData::new());
    let largest = 1008;
    let full = vec![0; largest * largest * 4];
    for _ in 0..MAX_ATLAS_PAGES {
        atlas.insert(largest as u32, largest as u32, &full).unwrap();
    }
    let words = data.words().len();
    let result = prepare_bitmap(&font, GlyphId::new(CBDT_DIAMOND), &mut atlas, &mut data);
    assert!(matches!(result, Err(GlyphError::AtlasFull)), "{result:?}");
    assert_eq!(data.words().len(), words);
}
