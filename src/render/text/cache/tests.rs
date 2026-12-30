use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use parley::{FontData, fontique::Blob};
use skrifa::{FontRef, GlyphId, MetadataProvider, bitmap::BitmapData, raw::TableProvider};

use super::{CacheStats, CachedGlyph, GlyphCache, warning::Warning};
use crate::{
    render::glyph::{
        GlyphData, hinting_instance,
        tests::{blob_curves, with_tables},
    },
    test_support::Random,
};

impl GlyphCache {
    /// The glyph blobs, to add some that no font has.
    pub(crate) fn data_mut(&mut self) -> &mut GlyphData {
        &mut self.data
    }
}

impl CacheStats {
    /// How often a kind of warning was logged.
    fn warned(&self, kind: Warning) -> u64 {
        self.warnings[kind as usize]
    }
}

/// The two halves of a paint cycle, which draw as boxes.
const BOXES: [u32; 2] = [178, 179];

/// Glyphs with the composite modes Clear and DestOver, which are drawn
/// approximately.
const APPROXIMATE: [u32; 2] = [120, 109];

/// Prepares `glyphs` of `font` in order in one cache, each bold or not.
///
/// Returns what each draws, and the cache.
fn prepare(font: &'static [u8], glyphs: &[(u32, bool)]) -> (Vec<Option<CachedGlyph>>, GlyphCache) {
    let glyphs: Vec<_> = glyphs
        .iter()
        .map(|&(glyph, embolden)| (glyph, embolden, 0))
        .collect();
    prepare_hinted(font, &glyphs)
}

/// Like [`prepare`], with each glyph also hinted at its pixels per em, unless
/// that is 0.
fn prepare_hinted(
    font: &'static [u8],
    glyphs: &[(u32, bool, u8)],
) -> (Vec<Option<CachedGlyph>>, GlyphCache) {
    let font = FontData::new(Blob::new(Arc::new(font)), 0);
    let mut cache = GlyphCache::default();
    let (font, coords) = (cache.font(&font), cache.coords([]));
    let drawn = glyphs
        .iter()
        .map(|&(glyph, embolden, ppem)| cache.glyph(font, coords, glyph, embolden, ppem))
        .collect();
    (drawn, cache)
}

fn plain(glyphs: &[u32]) -> Vec<(u32, bool)> {
    glyphs.iter().map(|&glyph| (glyph, false)).collect()
}

/// The box and approximation warnings after preparing `glyphs` in order.
fn warnings(glyphs: &[u32]) -> (u64, u64) {
    let (_, cache) = prepare(font_test_data::COLRV0V1_VARIABLE, &plain(glyphs));
    let warned = |kind| cache.stats.warned(kind);
    (warned(Warning::Box), warned(Warning::Approximate))
}

/// What each of `glyphs` of `font` draws, and the number of warnings of each
/// kind.
///
/// The names are "bitmap", "layers", "outline", "tofu" and "nothing".
fn kinds(font: &'static [u8], glyphs: &[u32]) -> (Vec<&'static str>, [u64; 4]) {
    let (drawn, cache) = prepare(font, &plain(glyphs));
    let tofu = cache.data().tofu();
    let kinds = drawn
        .iter()
        .map(|glyph| match *glyph {
            None => "nothing",
            Some(CachedGlyph::Bitmap(_)) => "bitmap",
            Some(CachedGlyph::Layers { .. }) => "layers",
            Some(CachedGlyph::Outline(offset)) if offset == tofu => "tofu",
            Some(CachedGlyph::Outline(_)) => "outline",
        })
        .collect();
    (kinds, cache.stats.warnings)
}

fn without_outlines(font: &[u8]) -> &'static [u8] {
    with_tables(font, &[(*b"glyf", None), (*b"loca", None)])
}

#[test]
fn each_kind_of_warning_is_logged_once_per_font() {
    let [box_a, box_b] = BOXES;
    let [approximate_a, approximate_b] = APPROXIMATE;
    assert_eq!(warnings(&[box_a, box_b]), (1, 0));
    assert_eq!(warnings(&[approximate_a, approximate_b]), (0, 1));
    assert_eq!(
        warnings(&[box_a, approximate_a, box_b, approximate_b]),
        (1, 1)
    );
    assert_eq!(
        warnings(&[approximate_a, box_a, approximate_b, box_b]),
        (1, 1)
    );
}

#[test]
fn every_glyph_of_a_bitmap_only_font_is_its_bitmap_nothing_or_tofu() {
    // The CBDT font has no outline table; the sbix font loses its own.
    // Glyph 0 of the CBDT font has a bitmap, that of the sbix font has none.
    for font in [
        font_test_data::CBDT,
        without_outlines(font_test_data::NOTO_HANDWRITING_SBIX),
    ] {
        let font_ref = FontRef::new(font).unwrap();
        let count = u32::from(font_ref.maxp().unwrap().num_glyphs());
        // Also two ids past the last glyph.
        let glyphs: Vec<u32> = (0..count + 2).collect();
        let expected: Vec<&str> = glyphs
            .iter()
            .map(|&glyph| {
                let bitmap = font_ref.bitmap_strikes().iter().any(|strike| {
                    strike
                        .get(GlyphId::new(glyph))
                        .is_some_and(|bitmap| !matches!(bitmap.data, BitmapData::Mask(_)))
                });
                match (bitmap, glyph) {
                    (true, _) => "bitmap",
                    (false, 0) => "tofu",
                    (false, _) => "nothing",
                }
            })
            .collect();
        // The space is one of the blank glyphs.
        let space = font_ref.charmap().map(' ').unwrap().to_u32();
        assert_eq!(expected[space as usize], "nothing");
        assert_eq!(kinds(font, &glyphs), (expected, [0; 4]));
    }
    assert_eq!(
        kinds(
            without_outlines(font_test_data::NOTO_HANDWRITING_SBIX),
            &[0]
        )
        .0,
        ["tofu"]
    );
}

#[test]
fn a_glyph_missing_from_an_outline_table_draws_tofu_and_warns() {
    // The sbix font has 13 glyphs in its glyf table.
    let font = font_test_data::NOTO_HANDWRITING_SBIX;
    assert_eq!(kinds(font, &[13, 14]), (vec!["tofu"; 2], [1, 0, 0, 0]));
    // Without the table, the same ids draw nothing.
    assert_eq!(
        kinds(without_outlines(font), &[13, 14]),
        (vec!["nothing"; 2], [0; 4])
    );
}

#[test]
fn a_color_glyph_whose_layers_have_no_outlines_draws_tofu_and_warns() {
    // Glyph 8 of the COLR font is a color glyph, glyph 2 a plain outline.
    let font = font_test_data::COLRV0V1;
    assert_eq!(kinds(font, &[8, 2]), (vec!["layers", "outline"], [0; 4]));
    assert_eq!(
        kinds(without_outlines(font), &[8, 2]),
        (vec!["tofu", "nothing"], [1, 0, 0, 0])
    );
}

#[test]
fn a_glyph_is_cached_separately_with_and_without_emboldening() {
    // Glyph 2 of the COLR font is a plain outline.
    let (drawn, cache) = prepare(
        font_test_data::COLRV0V1,
        &[(2, false), (2, true), (2, false), (2, true)],
    );
    let (Some(CachedGlyph::Outline(plain)), Some(CachedGlyph::Outline(bold))) =
        (drawn[0], drawn[1])
    else {
        panic!("{drawn:?}");
    };
    assert_ne!(plain, bold);
    assert_eq!(drawn[2..], drawn[..2]);
    assert_eq!(cache.stats.prepared, 2);
    // Bold first, then plain.
    let (again, cache) = prepare(
        font_test_data::COLRV0V1,
        &[(2, true), (2, false), (2, true)],
    );
    assert_ne!(again[0], again[1]);
    assert_eq!(again[2], again[0]);
    assert_eq!(cache.stats.prepared, 2);
}

#[test]
fn an_outline_that_cannot_be_emboldened_is_cached_once_as_the_plain_glyph() {
    // Glyph 171 of the COLR font is a plain outline whose contours enclose
    // no area together, so it has no orientation to grow along.
    for order in [[true, false, true], [false, true, false]] {
        let glyphs = order.map(|embolden| (171, embolden));
        let (drawn, cache) = prepare(font_test_data::COLRV0V1, &glyphs);
        assert!(
            matches!(drawn[0], Some(CachedGlyph::Outline(_))),
            "{drawn:?}"
        );
        assert!(drawn.iter().all(|glyph| *glyph == drawn[0]), "{drawn:?}");
        // Bold first is plain too; plain first prepares bold once to find
        // out, and draws the plain blob.
        assert_eq!(
            cache.stats.prepared,
            if order[0] { 1 } else { 2 },
            "{order:?}"
        );
    }
}

#[test]
fn color_and_bitmap_glyphs_are_not_emboldened() {
    // Glyph 8 of the COLR font has layers; glyph 0 of the CBDT font a bitmap.
    for (font, glyph) in [(font_test_data::COLRV0V1, 8), (font_test_data::CBDT, 0)] {
        for order in [[false, true], [true, false]] {
            let (drawn, cache) = prepare(font, &[(glyph, order[0]), (glyph, order[1])]);
            assert!(
                matches!(
                    drawn[0],
                    Some(CachedGlyph::Layers { .. } | CachedGlyph::Bitmap(_))
                ),
                "{drawn:?}"
            );
            assert_eq!(drawn[1], drawn[0]);
            assert_eq!(cache.stats.prepared, 1);
        }
    }
    // Nor is the box of a glyph that cannot be prepared, or a space.
    let (drawn, _) = prepare(
        font_test_data::NOTO_HANDWRITING_SBIX,
        &[(14, false), (14, true)],
    );
    assert_eq!(drawn[1], drawn[0]);
}

#[test]
fn color_bitmap_and_tofu_glyphs_are_prepared_once_whatever_the_ppem() {
    // Glyph 8 of the COLR font has layers, glyph 0 of the CBDT font a
    // bitmap, and glyph 14 of the sbix font is missing from its glyf table.
    for (font, glyph) in [
        (font_test_data::COLRV0V1, 8),
        (font_test_data::CBDT, 0),
        (font_test_data::NOTO_HANDWRITING_SBIX, 14),
    ] {
        for order in [
            [(false, 0), (false, 12), (true, 16), (false, 12)],
            [(true, 16), (false, 0), (false, 12), (true, 0)],
        ] {
            let glyphs = order.map(|(embolden, ppem)| (glyph, embolden, ppem));
            let (drawn, cache) = prepare_hinted(font, &glyphs);
            assert!(drawn[0].is_some(), "{glyph}");
            assert!(drawn.iter().all(|glyph| *glyph == drawn[0]), "{drawn:?}");
            assert_eq!(cache.stats.prepared, 1, "{glyph} {order:?}");
            assert_eq!(cache.stats.warned(Warning::Hinting), 0, "{glyph}");
        }
    }
}

#[test]
fn an_outline_is_prepared_once_per_ppem_and_bold() {
    // Glyph 2 of the COLR font is a plain outline.
    let glyphs = [
        (2, false, 0),
        (2, false, 16),
        (2, false, 16),
        (2, true, 16),
        (2, false, 12),
        (2, true, 16),
        (2, false, 0),
    ];
    let (drawn, cache) = prepare_hinted(font_test_data::COLRV0V1, &glyphs);
    let offsets: Vec<u32> = drawn
        .iter()
        .map(|glyph| match glyph {
            Some(CachedGlyph::Outline(offset)) => *offset,
            _ => panic!("{drawn:?}"),
        })
        .collect();
    assert_eq!(cache.stats.prepared, 4);
    assert_eq!(
        [offsets[2], offsets[5], offsets[6]],
        [offsets[1], offsets[3], offsets[0]]
    );
    let distinct = [offsets[0], offsets[1], offsets[3], offsets[4]];
    for (index, offset) in distinct.iter().enumerate() {
        assert!(!distinct[..index].contains(offset), "{offsets:?}");
    }
}

#[test]
fn hinting_instances_are_created_once_per_coordinates_and_ppem_and_styles_once_per_font() {
    for (font, autohinted) in [
        (font_test_data::NOTOSERIF_AUTOHINT_SHAPING, true),
        (font_test_data::TINOS_SUBSET, false),
    ] {
        let count = u32::from(FontRef::new(font).unwrap().maxp().unwrap().num_glyphs());
        let font = FontData::new(Blob::new(Arc::new(font)), 0);
        let mut cache = GlyphCache::default();
        let font = cache.font(&font);
        let coords = [cache.coords([]), cache.coords([0x2000])];
        for (index, ppem) in [(0, 12), (0, 16), (0, 12), (1, 12), (0, 16)] {
            for glyph in 0..count {
                cache.glyph(font, coords[index], glyph, false, ppem);
            }
        }
        assert_eq!(cache.stats.instances, 3, "{autohinted}");
        assert_eq!(cache.stats.styles, u64::from(autohinted));
        assert_eq!(cache.stats.warnings, [0; 4]);
    }
}

#[test]
fn a_font_whose_hinting_fails_draws_unhinted_and_warns_once() {
    // An undefined instruction in the font program, so that no instance
    // is created; or, with a control value program that does nothing, a
    // font program whose every function moves point 0 up by 512 pixels,
    // beyond `MAX_COORDINATE`, so that the glyphs that call one fail.
    let tinos = FontRef::new(font_test_data::TINOS_SUBSET).unwrap();
    let functions = tinos.maxp().unwrap().max_function_defs().unwrap() as u8;
    let moving: Vec<u8> = (0..functions)
        .flat_map(|function| {
            [
                0xB0, function, 0x2C, 0x00, 0xB9, 0, 0, 0x7F, 0xFF, 0x38, 0x2D,
            ]
        })
        .collect();
    let prep: (_, Option<&[u8]>) = (*b"prep", Some(&[0xB0, 0, 0x21]));
    for (tables, created) in [
        (&[(*b"fpgm", Some(&[0x8F][..]))][..], false),
        (&[(*b"fpgm", Some(&moving[..])), prep], true),
    ] {
        let font = with_tables(font_test_data::TINOS_SUBSET, tables);
        let font_ref = FontRef::new(font).unwrap();
        assert_eq!(hinting_instance(&font_ref, 12, &[], None).is_ok(), created);
        let glyphs = ['B', 'a'].map(|c| font_ref.charmap().map(c).unwrap().to_u32());
        let (drawn, cache) = prepare_hinted(
            font,
            &[
                (glyphs[0], false, 12),
                (glyphs[1], false, 9),
                (glyphs[0], false, 0),
            ],
        );
        assert_eq!(cache.stats.warned(Warning::Hinting), 1, "{created}");
        assert_eq!(cache.stats.warned(Warning::Box), 0, "{created}");
        let curves = |glyph: Option<CachedGlyph>| {
            let Some(CachedGlyph::Outline(offset)) = glyph else {
                panic!("{glyph:?}");
            };
            assert_ne!(offset, cache.data().tofu());
            blob_curves(cache.data().blob(offset))
        };
        // The same curves as the unhinted outline.
        assert_eq!(curves(drawn[0]), curves(drawn[2]), "{created}");
        assert!(!curves(drawn[1]).is_empty(), "{created}");
    }
}

#[test]
fn a_font_without_outlines_is_not_warned_about_for_hinting() {
    // The space of the CBDT font has no bitmap.
    let font = font_test_data::CBDT;
    let font_ref = FontRef::new(font).unwrap();
    let space = font_ref.charmap().map(' ').unwrap().to_u32();
    let (drawn, cache) = prepare_hinted(font, &[(space, false, 16)]);
    assert_eq!(drawn, [None]);
    assert_eq!(cache.stats.warnings, [0; 4]);
}

#[test]
fn a_glyph_that_draws_nothing_is_prepared_once_whatever_the_ppem() {
    let font = font_test_data::TINOS_SUBSET;
    let space = FontRef::new(font).unwrap().charmap().map(' ').unwrap();
    let glyphs = [(0, 16), (0, 0), (0, 12), (1, 16)];
    let glyphs = glyphs.map(|(bold, ppem)| (space.to_u32(), bold == 1, ppem));
    let (drawn, cache) = prepare_hinted(font, &glyphs);
    assert_eq!(drawn, [None; 4]);
    assert_eq!(cache.stats.prepared, 1);
}

#[test]
fn glyphs_asked_for_in_any_order_draw_what_each_draws_in_a_cache_of_its_own() {
    // What a glyph draws, wherever its cache keeps it.
    fn shape(cache: &GlyphCache, drawn: Option<CachedGlyph>) -> String {
        let curves = |offset| blob_curves(cache.data().blob(offset));
        match drawn {
            None => "nothing".into(),
            Some(CachedGlyph::Outline(offset)) => format!("{:?}", curves(offset)),
            Some(CachedGlyph::Bitmap(_)) => "bitmap".into(),
            Some(CachedGlyph::Layers { start, count }) => cache
                .layers(start, count)
                .iter()
                .map(|layer| format!("{:?} {:?};", layer.transform, curves(layer.glyph)))
                .collect(),
        }
    }
    let fonts = [
        font_test_data::COLRV0V1,
        font_test_data::COLRV0V1_VARIABLE,
        font_test_data::TINOS_SUBSET,
        font_test_data::CANTARELL_VF_TRIMMED,
        font_test_data::CBDT,
    ]
    .map(|data| FontData::new(Blob::new(Arc::new(data)), 0));
    let coords: [&[i16]; 3] = [&[], &[0x2000], &[-0x2000]];
    let draw = |cache: &mut GlyphCache, key: (usize, usize, u32, bool, u8)| {
        let (font, at, glyph, bold, ppem) = key;
        let (font, at) = (
            cache.font(&fonts[font]),
            cache.coords(coords[at].iter().copied()),
        );
        cache.glyph(font, at, glyph, bold, ppem)
    };
    let mut random = Random::new(1);
    let mut shared = GlyphCache::default();
    let mut known = HashMap::new();
    for _ in 0..20_000 {
        // Ids 128 and 256 apart, so that many glyphs contend for few places.
        let key = (
            random.below(fonts.len()),
            random.below(coords.len()),
            (2 + random.below(3) + 128 * random.below(2)) as u32,
            random.below(2) == 1,
            [0, 12, 16][random.below(3)],
        );
        let drawn = draw(&mut shared, key);
        let (first, expected) = known.entry(key).or_insert_with(|| {
            let mut alone = GlyphCache::default();
            let expected = draw(&mut alone, key);
            (drawn, shape(&alone, expected))
        });
        assert_eq!(drawn, *first, "{key:?}");
        assert_eq!(shape(&shared, drawn), *expected, "{key:?}");
    }
    let shapes: HashSet<_> = known.values().map(|(_, shape)| shape).collect();
    assert!(
        known.len() > 500 && shapes.len() > 60,
        "{} {}",
        known.len(),
        shapes.len()
    );
}
