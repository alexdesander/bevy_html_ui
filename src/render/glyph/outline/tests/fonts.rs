//! Outlines of fonts.

use std::collections::HashMap;

use skrifa::{FontRef, GlyphId, Tag, outline::DrawError};

use crate::render::glyph::{
    GlyphData, GlyphError, OutlineBuilder, prepare_color, prepare_outline,
    tests::{blob_curves, glyph_ids, test_fonts, with_tables},
};

#[test]
fn a_font_without_units_per_em_is_malformed_for_outlines_and_color_glyphs() {
    let font = font_test_data::COLRV0V1;
    let head = FontRef::new(font).unwrap().table_data(Tag::new(b"head"));
    let mut head = head.unwrap().as_bytes().to_vec();
    head[18..20].copy_from_slice(&0u16.to_be_bytes());
    let zero = with_tables(font, &[(*b"head", Some(&head))]);
    let missing = with_tables(font, &[(*b"head", None)]);
    let (mut builder, mut data, mut layers) = (OutlineBuilder::new(), GlyphData::new(), Vec::new());
    let words = data.words().len();
    for (name, bytes) in [("zero", zero), ("no head", missing)] {
        let font = FontRef::new(bytes).unwrap();
        // Glyph 2 is a plain outline.
        let outline = prepare_outline(
            &font,
            GlyphId::new(2),
            &[],
            None,
            0.0,
            &mut builder,
            &mut data,
        );
        assert!(
            matches!(outline, Err(GlyphError::Font(DrawError::Malformed))),
            "{name}: {outline:?}"
        );
        let mut colored = 0;
        let mut clips = HashMap::new();
        for glyph in glyph_ids(&font) {
            let color = prepare_color(
                &font,
                glyph,
                &[],
                &mut clips,
                &mut builder,
                &mut data,
                &mut layers,
            );
            if !matches!(color, Ok(None)) {
                colored += 1;
                assert!(
                    matches!(color, Err(GlyphError::Font(DrawError::Malformed))),
                    "{name}, glyph {glyph}: {color:?}"
                );
            }
        }
        assert!(colored > 100, "{name}: {colored}");
    }
    assert_eq!(data.words().len(), words);
    assert!(layers.is_empty());
    // The unchanged font prepares both.
    let font = FontRef::new(font).unwrap();
    assert!(
        prepare_outline(
            &font,
            GlyphId::new(2),
            &[],
            None,
            0.0,
            &mut builder,
            &mut data
        )
        .is_ok_and(|outline| outline.is_some())
    );
    assert!(
        prepare_color(
            &font,
            GlyphId::new(168),
            &[],
            &mut HashMap::new(),
            &mut builder,
            &mut data,
            &mut layers
        )
        .unwrap()
        .is_some()
    );
}

#[test]
fn variation_coordinates_change_the_outline() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    for (name, font, locations) in &test_fonts()[2..] {
        let (light, heavy) = (&locations[0], &locations[2]);
        let changed = glyph_ids(font).any(|glyph| {
            let [light, heavy] = [light, heavy].map(|coords| {
                let outline =
                    prepare_outline(font, glyph, coords, None, 0.0, &mut builder, &mut data);
                outline.unwrap().map(|outline| {
                    let curves = blob_curves(data.blob(outline.offset));
                    curves
                        .into_iter()
                        .map(|(_, points)| points)
                        .collect::<Vec<_>>()
                })
            });
            light != heavy
        });
        assert!(changed, "{name} looks the same at every location");
    }
}

#[test]
fn a_missing_glyph_is_an_error() {
    let (_, font, _) = &test_fonts()[0];
    let result = prepare_outline(
        font,
        GlyphId::new(60_000),
        &[],
        None,
        0.0,
        &mut OutlineBuilder::new(),
        &mut GlyphData::new(),
    );
    assert!(matches!(result, Err(GlyphError::Font(_))));
}

#[test]
fn a_font_without_outlines_says_so() {
    // The CBDT test font has no glyf, CFF or CFF2 table.
    let font = FontRef::new(font_test_data::CBDT).unwrap();
    for glyph in [0, 1, 60_000] {
        let result = prepare_outline(
            &font,
            GlyphId::new(glyph),
            &[],
            None,
            0.0,
            &mut OutlineBuilder::new(),
            &mut GlyphData::new(),
        );
        assert!(matches!(result, Err(GlyphError::NoOutlines)), "{result:?}");
    }
}
