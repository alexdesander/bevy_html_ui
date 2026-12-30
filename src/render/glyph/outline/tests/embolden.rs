//! Synthetic bold.

use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::render::glyph::{
    GlyphData, OutlineBuilder, SYNTHETIC_BOLD, bounds,
    format::COARSEST_EM_PER_UNIT,
    outline::polygons,
    prepare_outline, reference,
    tests::{assert_banded_is_unbanded, assert_near, glyph_ids, outline_words, test_fonts},
    validate::validate,
};

/// "B" of the glyf font and of the CFF font, whose outer contours wind
/// clockwise and counter-clockwise.
fn both_windings() -> [(&'static str, FontRef<'static>, GlyphId); 2] {
    let fonts = test_fonts();
    [&fonts[0], &fonts[1]]
        .map(|(name, font, _)| (*name, font.clone(), font.charmap().map('B').unwrap()))
}

#[test]
fn an_emboldened_outline_grows_by_half_the_amount_on_every_side() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    for (name, font, glyph) in both_windings() {
        let plain = prepare_outline(&font, glyph, &[], None, 0.0, &mut builder, &mut data);
        let plain = bounds(data.blob(plain.unwrap().unwrap().offset));
        let bold = prepare_outline(
            &font,
            glyph,
            &[],
            None,
            SYNTHETIC_BOLD,
            &mut builder,
            &mut data,
        );
        let bold = bold.unwrap().unwrap();
        assert!(bold.emboldened, "{name}");
        validate(data.blob(bold.offset)).unwrap();
        let bold = bounds(data.blob(bold.offset));
        let half = SYNTHETIC_BOLD / 2.0;
        for (side, grown) in [
            plain[0] - bold[0],
            plain[1] - bold[1],
            bold[2] - plain[2],
            bold[3] - plain[3],
        ]
        .into_iter()
        .enumerate()
        {
            assert!(
                (grown - half).abs() <= half * 0.1,
                "{name}: side {side} grew {grown} em"
            );
        }
    }
}

#[test]
fn an_emboldened_outline_keeps_its_counters_open() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    let pixel = [1.0 / 256.0; 2];
    for (name, font, glyph) in both_windings() {
        let plain = prepare_outline(&font, glyph, &[], None, 0.0, &mut builder, &mut data);
        let plain = data.blob(plain.unwrap().unwrap().offset).to_vec();
        let bold = prepare_outline(
            &font,
            glyph,
            &[],
            None,
            SYNTHETIC_BOLD,
            &mut builder,
            &mut data,
        );
        let bold = data.blob(bold.unwrap().unwrap().offset);
        // Down the middle of the glyph: the centers of the empty runs
        // between inked ones are the centers of the counters.
        let [min_x, min_y, max_x, max_y] = bounds(&plain);
        let x = (min_x + max_x) / 2.0;
        let steps = 400;
        let inked: Vec<bool> = (0..=steps)
            .map(|step| {
                let y = min_y + (max_y - min_y) * step as f32 / steps as f32;
                reference::coverage(&plain, [x, y], pixel) > 0.5
            })
            .collect();
        let mut counters = Vec::new();
        let mut start = None;
        for (step, &ink) in inked.iter().enumerate() {
            match (ink, start) {
                (false, None) if step > 0 && inked[step - 1] => start = Some(step),
                (true, Some(first)) => {
                    counters.push((first + step) as f32 / 2.0);
                    start = None;
                }
                _ => {}
            }
        }
        assert_eq!(counters.len(), 2, "{name}");
        for step in counters {
            let y = min_y + (max_y - min_y) * step / steps as f32;
            assert_eq!(reference::coverage(&plain, [x, y], pixel), 0.0, "{name}");
            assert_eq!(
                reference::coverage(bold, [x, y], pixel),
                0.0,
                "{name} at {y}"
            );
        }
    }
}

#[test]
fn an_emboldened_outline_is_drawn_the_same_banded_and_unbanded() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    for (name, font, locations) in test_fonts() {
        for glyph in glyph_ids(&font).take(40) {
            let prepared = prepare_outline(
                &font,
                glyph,
                &locations[0],
                None,
                SYNTHETIC_BOLD,
                &mut builder,
                &mut data,
            );
            let Some(outline) = prepared.unwrap() else {
                continue;
            };
            let blob = data.blob(outline.offset);
            validate(blob).unwrap();
            assert_banded_is_unbanded(blob, &format!("{name} {glyph:?}"), &[12.0, 48.0, 200.0], 24);
        }
    }
}

#[test]
fn no_embolden_amount_leaves_the_outline_as_it_was() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    for (name, font, glyph) in both_windings() {
        let mut prepare = |amount: f32| {
            let outline = prepare_outline(&font, glyph, &[], None, amount, &mut builder, &mut data);
            let outline = outline.unwrap().unwrap();
            (
                outline_words(&data, outline.offset).to_vec(),
                outline.emboldened,
            )
        };
        let plain = prepare(0.0);
        assert!(!plain.1, "{name}");
        for amount in [
            -0.0,
            -SYNTHETIC_BOLD,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            assert_eq!(prepare(amount), plain, "{name} at {amount}");
        }
        let bold = prepare(SYNTHETIC_BOLD);
        assert!(bold.1, "{name}");
        assert_ne!(bold.0, plain.0, "{name}");
    }
}

#[test]
fn an_emboldened_outline_beyond_the_limits_is_drawn_plain() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    let square: &[[f32; 2]] = &[[-32.0, -32.0], [32.0, -32.0], [32.0, 32.0], [-32.0, 32.0]];
    // A figure of eight has no area, so no orientation to grow along.
    let eight: &[[f32; 2]] = &[
        [0.0, 0.0],
        [1.0, 0.0],
        [1.0, 1.0],
        [0.0, 0.0],
        [-1.0, -1.0],
        [-1.0, 0.0],
    ];
    for contour in [square, eight] {
        polygons(&mut builder, &[contour]);
        let plain = builder.finish(&mut data).unwrap().unwrap();
        polygons(&mut builder, &[contour]);
        let bold = builder.finish_emboldened(&mut data, [SYNTHETIC_BOLD; 2]);
        let bold = bold.unwrap().unwrap();
        assert!(!bold.emboldened, "{contour:?}");
        assert_eq!(
            outline_words(&data, plain),
            outline_words(&data, bold.offset),
            "{contour:?}"
        );
    }
}

/// The blob of the polygons `contours`, emboldened by `amount` em, checked
/// to validate and to draw the same banded and unbanded.
fn emboldened(contours: &[&[[f32; 2]]], amount: f32) -> Vec<u32> {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    polygons(&mut builder, contours);
    let outline = builder
        .finish_emboldened(&mut data, [amount; 2])
        .unwrap()
        .unwrap();
    let words = outline_words(&data, outline.offset).to_vec();
    assert_banded_is_unbanded(&words, &format!("{contours:?}"), &[12.0, 200.0], 12);
    words
}

/// The unit square, clockwise as in glyf.
const SQUARE: &[[f32; 2]] = &[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];

#[test]
fn degenerate_contours_do_not_disturb_emboldening() {
    let half = SYNTHETIC_BOLD / 2.0;
    let square = emboldened(&[SQUARE], SYNTHETIC_BOLD);
    let grown = bounds(&square);
    assert_near(
        &grown,
        &[-half, -half, 1.0 + half, 1.0 + half],
        1e-3,
        "grown",
    );
    // A trailing single point, and a contour whose points are all one.
    let point: &[[f32; 2]] = &[[2.0, 2.0]];
    assert_eq!(emboldened(&[SQUARE, point], SYNTHETIC_BOLD), square);
    let same: &[[f32; 2]] = &[[2.0, 2.0], [2.0, 2.0], [2.0, 2.0]];
    assert_eq!(emboldened(&[SQUARE, same], SYNTHETIC_BOLD), square);
    // Every corner twice and the start again at the end.
    let repeated: &[[f32; 2]] = &[
        [0.0, 0.0],
        [0.0, 0.0],
        [0.0, 1.0],
        [0.0, 1.0],
        [1.0, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
        [1.0, 0.0],
        [0.0, 0.0],
    ];
    assert_eq!(emboldened(&[repeated], SYNTHETIC_BOLD), square);
    // A two-point contour encloses nothing and turns back on itself at
    // both ends, so it stays where it is.
    let line: &[[f32; 2]] = &[[2.0, 0.0], [3.0, 0.5]];
    let with_line = emboldened(&[SQUARE, line], SYNTHETIC_BOLD);
    assert_eq!(bounds(&with_line), [grown[0], grown[1], 3.0, grown[3]]);
    let pixel = [1.0 / 32.0; 2];
    for x in [0.5, 1.0 + half * 0.5, 2.5] {
        let em = [x, 0.1];
        assert_eq!(
            reference::coverage(&with_line, em, pixel),
            reference::coverage(&square, em, pixel),
            "{em:?}"
        );
    }
}

#[test]
fn mixed_winding_overlaps_and_thin_or_touching_features_embolden_validly() {
    let half = SYNTHETIC_BOLD / 2.0;
    let pixel = [1.0 / 64.0; 2];
    // A smaller contour wound the other way, apart from the larger one:
    // the outline's orientation is the larger one's, which grows.
    let reversed: &[[f32; 2]] = &[[2.0, 0.0], [2.5, 0.0], [2.5, 0.5], [2.0, 0.5]];
    let mixed = emboldened(&[SQUARE, reversed], SYNTHETIC_BOLD);
    assert!(
        (bounds(&mixed)[1] + half).abs() < 1e-3,
        "{:?}",
        bounds(&mixed)
    );
    assert_eq!(reference::coverage(&mixed, [2.25, 0.25], pixel), 1.0);
    // Overlapping contours wound the same way each grow, and their overlap
    // is covered once.
    let overlapping: &[[f32; 2]] = &[[0.5, 0.5], [0.5, 1.5], [1.5, 1.5], [1.5, 0.5]];
    let overlap = emboldened(&[SQUARE, overlapping], SYNTHETIC_BOLD);
    assert_eq!(reference::coverage(&overlap, [0.75, 0.75], pixel), 1.0);
    assert_eq!(
        reference::coverage(&overlap, [1.5 + half / 2.0, 1.0], [1e-3; 2]),
        1.0
    );
    assert_eq!(
        reference::coverage(&overlap, [1.0, -half / 2.0], [1e-3; 2]),
        1.0
    );
    // A stroke thinner than the amount grows like any other.
    let width = 1.0 / 1024.0;
    let thin: &[[f32; 2]] = &[[0.0, 0.0], [0.0, 1.0], [width, 1.0], [width, 0.0]];
    let [min_x, _, max_x, _] = bounds(&emboldened(&[thin], SYNTHETIC_BOLD));
    assert!(
        (max_x - min_x - width - SYNTHETIC_BOLD).abs() < 1e-3,
        "{min_x} {max_x}"
    );
    // A counter thinner than the amount closes: its edges are held back
    // where they would cross, and what is left is covered, not inverted.
    let gap: &[[f32; 2]] = &[
        [0.5, 0.2],
        [0.5 + width, 0.2],
        [0.5 + width, 0.8],
        [0.5, 0.8],
    ];
    let closed = emboldened(&[SQUARE, gap], SYNTHETIC_BOLD);
    let open = emboldened(&[SQUARE, gap], 0.0);
    let center = [0.5 + width / 2.0, 0.5];
    assert!(reference::coverage(&open, center, [1e-4; 2]) < 0.01);
    for pixels_per_em in [12.0, 64.0, 1e4] {
        let coverage = reference::coverage(&closed, center, [1.0 / pixels_per_em; 2]);
        assert!(coverage > 0.99, "{pixels_per_em}: {coverage}");
    }
    // A short, sharp notch in the top edge: its tip is held back by the
    // notch's short edges instead of shooting out above the glyph.
    let side = 0.01f32;
    let (dx, dy) = (
        side * 15f32.to_radians().sin(),
        side * 15f32.to_radians().cos(),
    );
    let notch: &[[f32; 2]] = &[
        [0.0, 0.0],
        [0.0, 1.0],
        [0.5 - dx, 1.0],
        [0.5, 1.0 - dy],
        [0.5 + dx, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
    ];
    let top = bounds(&emboldened(&[notch], SYNTHETIC_BOLD))[3];
    assert!((top - 1.0 - half).abs() < 1e-3, "{top}");
    // A square with a slit cut into it from its bottom edge, a contour that
    // touches itself; and two squares that touch at a corner.
    let slit: &[[f32; 2]] = &[
        [0.0, 0.0],
        [0.0, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
        [0.5, 0.0],
        [0.5, 0.5],
        [0.5, 0.0],
    ];
    let slit = emboldened(&[slit], SYNTHETIC_BOLD);
    assert_eq!(
        bounds(&slit),
        bounds(&emboldened(&[SQUARE], SYNTHETIC_BOLD))
    );
    let corner: &[[f32; 2]] = &[[1.0, 1.0], [1.0, 2.0], [2.0, 2.0], [2.0, 1.0]];
    let touching = emboldened(&[SQUARE, corner], SYNTHETIC_BOLD);
    assert_eq!(reference::coverage(&touching, [1.0, 1.0], [1e-3; 2]), 1.0);
    // Far more than synthetic bold's amount still makes a valid outline.
    for amount in [0.2, 0.5, 2.0] {
        emboldened(&[SQUARE, reversed, overlapping], amount);
        emboldened(&[thin], amount);
    }
}

#[test]
fn every_glyph_of_the_test_fonts_prepares_and_emboldens_into_a_valid_blob() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    // Quantization moves a bound by up to half a coarsest unit.
    let tolerance = COARSEST_EM_PER_UNIT;
    for (name, font, locations) in test_fonts() {
        let mut grown = 0;
        for coords in &locations {
            for glyph in glyph_ids(&font) {
                let plain =
                    prepare_outline(&font, glyph, coords, None, 0.0, &mut builder, &mut data);
                let Some(plain) = plain.unwrap() else {
                    continue;
                };
                assert!(!plain.emboldened);
                let plain = bounds(data.blob(plain.offset));
                let bold = prepare_outline(
                    &font,
                    glyph,
                    coords,
                    None,
                    SYNTHETIC_BOLD,
                    &mut builder,
                    &mut data,
                );
                let bold = data.blob(bold.unwrap().unwrap().offset);
                let case = format!("{name} {glyph:?} at {coords:?}");
                validate(bold).unwrap_or_else(|error| panic!("{case}: {error}"));
                // The ink box never shrinks.
                let bold_bounds = bounds(bold);
                for side in 0..2 {
                    assert!(bold_bounds[side] <= plain[side] + tolerance, "{case}");
                    assert!(
                        bold_bounds[side + 2] >= plain[side + 2] - tolerance,
                        "{case}"
                    );
                }
                if bold_bounds != plain {
                    grown += 1;
                }
                if glyph.to_u32() % 7 == 0 {
                    assert_banded_is_unbanded(bold, &case, &[12.0, 200.0], 12);
                }
            }
        }
        assert!(grown > 0, "{name}");
    }
}
