//! Which strike is used.

use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    bitmap::{BitmapData, BitmapFormat},
    instance::Size,
    raw::TableProvider,
};

use super::{
    AT_64, CBDT_DIAMOND, assert_bounds, assert_chosen, cbdt_subtables, hand_pngs, prepare, refused,
};
use crate::render::glyph::{
    bitmap::MAX_BITMAP_STRIKES,
    bounds,
    tests::{SBIX_HAND, hand_png, sbix_font, with_tables},
};

#[test]
fn the_largest_usable_strike_is_chosen_past_unusable_larger_ones() {
    let [png, large, truncated] = hand_pngs();
    let usable = (64, [-8, 8], png);
    for strikes in [
        [(5000, [4, -27], png), usable],
        [(0, [4, -27], png), usable],
        [(200, [4, -27], large), usable],
        [(200, [i16::MAX, 0], png), usable],
        [(200, [4, -27], truncated), usable],
        // Table order does not matter.
        [usable, (5000, [4, -27], png)],
    ] {
        assert_chosen(&strikes, AT_64);
    }
    // Of two usable strikes, the larger.
    assert_chosen(&[usable, (128, [0, 0], png)], [0.0, 0.0, 1.0, 1.0]);
    // None usable: the reason the largest was not.
    let strikes = [(200, [4, -27], large), (5000, [4, -27], png)];
    refused(
        sbix_font(&strikes),
        "the strike's ppem is out of range",
        "none usable",
    );
}

#[test]
fn only_the_first_strikes_are_examined() {
    let png = hand_png();
    let mut strikes = vec![(0, [4, -27], png); MAX_BITMAP_STRIKES - 1];
    strikes.push((64, [-8, 8], png));
    assert_chosen(&strikes, AT_64);
    strikes.insert(0, (0, [4, -27], png));
    refused(
        sbix_font(&strikes),
        "the strike's ppem is out of range",
        "one too many",
    );
}

#[test]
fn of_strikes_with_the_same_ppem_the_usable_one_is_chosen() {
    let [png, large, truncated] = hand_pngs();
    let usable = (64, [-8, 8], png);
    for unusable in [
        (64, [4, -27], truncated),
        (64, [4, -27], large),
        (64, [i16::MAX, 0], png),
    ] {
        assert_chosen(&[unusable, usable], AT_64);
        assert_chosen(&[usable, unusable], AT_64);
    }
    // Two usable ones: either, the same every time.
    let other = (64, [0, 0], png);
    let (result, first, _) = prepare(sbix_font(&[usable, other]), SBIX_HAND);
    result.unwrap().unwrap();
    let (_, again, _) = prepare(sbix_font(&[usable, other]), SBIX_HAND);
    assert_eq!(first, again);
    let rectangles = [AT_64, [0.0, 0.0, 2.0, 2.0]];
    assert!(rectangles.contains(&bounds(&first)), "{first:?}");
}

#[test]
fn the_largest_usable_strike_is_chosen_in_every_table_order() {
    let [png, large, truncated] = hand_pngs();
    let mut order = [
        (5000, [4, -27], png),
        (200, [4, -27], large),
        (128, [0, 0], png),
        (150, [i16::MAX, 0], png),
        (64, [-8, 8], png),
        (140, [4, -27], truncated),
    ];
    // Every permutation, by Heap's algorithm.
    let mut counters = [0; 6];
    let check = |order: &[(u16, [i16; 2], &[u8]); 6]| {
        assert_chosen(order, [0.0, 0.0, 1.0, 1.0]);
    };
    check(&order);
    let mut index = 0;
    let mut permutations = 1;
    while index < 6 {
        if counters[index] < index {
            order.swap(if index % 2 == 0 { 0 } else { counters[index] }, index);
            check(&order);
            permutations += 1;
            counters[index] += 1;
            index = 0;
        } else {
            counters[index] = 0;
            index += 1;
        }
    }
    assert_eq!(permutations, 720);
}

/// The CBDT test font with the strikes of the given ppem made monochrome:
/// their images are read as masks of 1 bit per pixel in whole bytes (image
/// format 1).
fn cbdt_with_masks(ppems: &[u8]) -> Vec<u8> {
    let mut bytes = font_test_data::CBDT.to_vec();
    for (record, header) in cbdt_subtables() {
        if ppems.contains(&bytes[record + 45]) {
            // The bit depth.
            bytes[record + 46] = 1;
            bytes[header + 3] = 1;
        }
    }
    bytes
}

#[test]
fn mask_strikes_are_passed_over() {
    let largest_mask = cbdt_with_masks(&[128]);
    let font = FontRef::new(&largest_mask).unwrap();
    let kinds: Vec<(f32, bool)> = font
        .bitmap_strikes()
        .iter()
        .filter_map(|strike| strike.get(GlyphId::new(CBDT_DIAMOND)))
        .map(|bitmap| (bitmap.ppem_y, matches!(bitmap.data, BitmapData::Mask(_))))
        .collect();
    assert_eq!(kinds, [(16.0, false), (64.0, false), (128.0, true)]);
    // The 64 ppem strike.
    let (result, blob, upload) = prepare(&largest_mask, CBDT_DIAMOND);
    result.unwrap().unwrap();
    assert_bounds(&blob, [6.0 / 64.0, 0.0, 45.0 / 64.0, 52.0 / 64.0]);
    assert_eq!(upload.unwrap().width, 40);
    // Masks only, in every strike: no color bitmap, and no error.
    let masks = cbdt_with_masks(&[16, 64, 128]);
    let font = FontRef::new(&masks).unwrap();
    assert!(font.bitmap_strikes().iter().all(|strike| {
        matches!(
            strike.get(GlyphId::new(CBDT_DIAMOND)).unwrap().data,
            BitmapData::Mask(_)
        )
    }));
    assert!(matches!(prepare(&masks, CBDT_DIAMOND).0, Ok(None)));
}

#[test]
fn a_glyph_without_a_color_bitmap_has_none() {
    assert!(matches!(prepare(font_test_data::CBDT, 1).0, Ok(None)));
    assert!(matches!(
        prepare(font_test_data::TINOS_SUBSET, 1).0,
        Ok(None)
    ));
    // Monochrome bitmaps: EBDT, here also as CBDT tables.
    let ebdt = with_tables(
        font_test_data::EMBEDDED_BITMAPS,
        &[(*b"CBDT", None), (*b"CBLC", None)],
    );
    let font = FontRef::new(ebdt).unwrap();
    assert_eq!(font.bitmap_strikes().format(), Some(BitmapFormat::Ebdt));
    assert!(
        font.bitmap_strikes()
            .glyph_for_size(Size::unscaled(), GlyphId::new(1))
            .is_some()
    );
    assert!(matches!(prepare(ebdt, 1).0, Ok(None)));
    let font = FontRef::new(font_test_data::EMBEDDED_BITMAPS).unwrap();
    let (ebdt, eblc) = (font.ebdt().unwrap(), font.eblc().unwrap());
    let masks = with_tables(
        font_test_data::EMBEDDED_BITMAPS,
        &[
            (*b"CBDT", Some(ebdt.offset_data().as_bytes())),
            (*b"CBLC", Some(eblc.offset_data().as_bytes())),
        ],
    );
    let font = FontRef::new(masks).unwrap();
    let strike = font.bitmap_strikes().get(0).unwrap();
    assert!(matches!(
        strike.get(GlyphId::new(1)).unwrap().data,
        BitmapData::Mask(_)
    ));
    assert!(matches!(prepare(masks, 1).0, Ok(None)));
}
