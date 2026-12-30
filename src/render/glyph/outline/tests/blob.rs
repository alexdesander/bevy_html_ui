//! What the blob of an outline holds.

use skrifa::outline::OutlinePen;

use crate::render::glyph::{
    GlyphData, GlyphError, OutlineBuilder, bounds,
    format::{
        BAND_COUNT_MASK, COARSEST_EM_PER_UNIT, FINEST_EM_PER_UNIT, HEADER_WORDS, MAX_CURVES,
        MAX_CURVES_PER_BAND, band_counts, list,
    },
    outline::polygons,
    reference,
    tests::{assert_banded_is_unbanded, blob_curves},
};

#[test]
fn a_horizontal_line_is_in_no_horizontal_band() {
    let mut builder = OutlineBuilder::new();
    polygons(&mut builder, &[&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]]]);
    let mut data = GlyphData::new();
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let blob = data.blob(offset);
    let curves = blob_curves(blob);
    let horizontal = curves
        .iter()
        .find(|(_, points)| points.iter().all(|point| point[1] == 0.0))
        .unwrap()
        .0;

    let [vertical_count, horizontal_count] = band_counts(blob[0]);
    let entries = |header: u32| list(blob, header).collect::<Vec<_>>();
    let headers = &blob[HEADER_WORDS..];
    for &header in &headers[..horizontal_count] {
        assert!(!entries(header).contains(&horizontal));
    }
    let vertical = &headers[horizontal_count..horizontal_count + vertical_count];
    assert!(
        vertical
            .iter()
            .any(|&header| entries(header).contains(&horizontal))
    );
}

#[test]
fn a_glyph_at_the_curve_limits_is_accepted() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    // 64 × 64 small squares: exactly the most curves a glyph may have.
    let squares: Vec<[[f32; 2]; 4]> = (0..64 * 64)
        .map(|index| {
            let [x, y] = [index % 64, index / 64].map(|cell| cell as f32 / 64.0);
            let side = 1.0 / 128.0;
            [[x, y], [x + side, y], [x + side, y + side], [x, y + side]]
        })
        .collect();
    let corners: Vec<&[[f32; 2]]> = squares.iter().map(|square| &square[..]).collect();
    assert_eq!(corners.len() * 4, MAX_CURVES);
    polygons(&mut builder, &corners);
    let offset = builder.finish(&mut data).unwrap().unwrap();
    assert_eq!(blob_curves(data.blob(offset)).len(), MAX_CURVES);
    // One more curve: a loop that returns to its start.
    polygons(&mut builder, &corners);
    builder.move_to(2.0, 2.0);
    builder.quad_to(2.5, 3.0, 2.0, 2.0);
    assert!(matches!(
        builder.finish(&mut data),
        Err(GlyphError::TooManyCurves)
    ));

    // Thin rectangles side by side: every horizontal band holds exactly
    // the most curves a band may hold.
    for column in 0..MAX_CURVES_PER_BAND / 2 {
        let x = column as f32 / 256.0;
        polygons(
            &mut builder,
            &[&[[x, 0.0], [x + 0.002, 0.0], [x + 0.002, 1.0], [x, 1.0]]],
        );
    }
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let blob = data.blob(offset);
    let header = blob[HEADER_WORDS];
    assert_eq!((header & BAND_COUNT_MASK) as usize, MAX_CURVES_PER_BAND);
}

#[test]
fn a_control_point_at_sixty_four_em_is_quantized_exactly_and_drawn() {
    // Every control point is within the limit, but the cubic is exactly
    // one quadratic through (-32, -32), (64, 0) and (-32, 32), which
    // reaches x = 16 em, closed by a vertical line.
    let mut builder = OutlineBuilder::new();
    let third = 64.0 / 3.0;
    builder.move_to(-32.0, -32.0);
    builder.curve_to(32.0, -32.0 + third, 32.0, 32.0 - third, -32.0, 32.0);
    builder.close();
    let mut data = GlyphData::new();
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let blob = data.blob(offset);
    assert_eq!(f32::from_bits(blob[1]), COARSEST_EM_PER_UNIT);
    assert_eq!(bounds(blob), [-32.0, -32.0, 64.0, 32.0]);
    assert!(
        blob_curves(blob)
            .iter()
            .any(|(_, points)| points[1] == [64.0, 0.0])
    );

    let pixel = [1.0 / 16.0; 2];
    assert_eq!(reference::coverage(blob, [0.0, 0.0], pixel), 1.0);
    assert_eq!(reference::coverage(blob, [-31.0, 31.0], pixel), 1.0);
    for outside in [[20.0, 0.0], [60.0, 0.0], [-33.0, 0.0], [0.0, 31.9]] {
        assert_eq!(reference::coverage(blob, outside, pixel), 0.0);
    }
    assert_banded_is_unbanded(blob, "the cubic", &[16.0], 48);
}

#[test]
fn adjacent_bands_with_the_same_curves_share_one_list() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    // A tall rectangle, and small squares in its upper half only, so the
    // lower horizontal bands all hold just the rectangle's two sides.
    let squares: Vec<[[f32; 2]; 4]> = (0..8)
        .map(|index| {
            let low = 0.51 + index as f32 / 16.0;
            [[0.2, low], [0.3, low], [0.3, low + 0.03], [0.2, low + 0.03]]
        })
        .collect();
    let rectangle = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let mut corners: Vec<&[[f32; 2]]> = squares.iter().map(|square| &square[..]).collect();
    corners.push(&rectangle);
    polygons(&mut builder, &corners);
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let blob = data.blob(offset);

    let horizontal_count = band_counts(blob[0])[1];
    assert!(horizontal_count >= 4);
    let headers = &blob[HEADER_WORDS..HEADER_WORDS + horizontal_count];
    assert_eq!(headers[0] & BAND_COUNT_MASK, 2);
    assert_eq!(headers[0], headers[1]);
}

#[test]
fn curves_that_round_to_a_point_are_dropped() {
    let mut builder = OutlineBuilder::new();
    // A repeated corner, and one a fraction of a unit from the last.
    polygons(
        &mut builder,
        &[&[
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [1.000_01, 1.000_01],
            [0.0, 1.0],
        ]],
    );
    let mut data = GlyphData::new();
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let curves = blob_curves(data.blob(offset));
    let corners: Vec<[f32; 2]> = curves.iter().map(|(_, points)| points[0]).collect();
    assert_eq!(corners, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
}

#[test]
fn coordinates_beyond_four_em_coarsen_the_units() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    let mut em_per_unit = |extent: f32| {
        polygons(&mut builder, &[&[[0.0, 0.0], [extent, 0.0], [0.0, 1.0]]]);
        let offset = builder.finish(&mut data).unwrap().unwrap();
        f32::from_bits(data.words()[offset as usize + 1])
    };
    assert_eq!(em_per_unit(3.9), FINEST_EM_PER_UNIT);
    assert_eq!(em_per_unit(4.5), FINEST_EM_PER_UNIT * 2.0);
    assert_eq!(em_per_unit(20.0), FINEST_EM_PER_UNIT * 8.0);
    assert_eq!(em_per_unit(32.0), FINEST_EM_PER_UNIT * 16.0);
}
