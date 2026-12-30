//! Drawing into a builder.

use kurbo::{CubicBez, ParamCurve, ParamCurveNearest, Point, QuadBez};
use skrifa::{MetadataProvider, outline::OutlinePen};

use crate::render::glyph::{
    GlyphData, GlyphError, OutlineBuilder,
    format::{FINEST_EM_PER_UNIT, MAX_CURVES, MAX_CURVES_PER_BAND, band_counts, points_start},
    outline::{builder::CUBIC_TOLERANCE, polygons},
    prepare_outline,
    tests::{blob_curves, test_fonts},
};

#[test]
fn a_cubic_outline_stays_within_tolerance() {
    // On the unit grid, so rounding leaves the end points alone.
    let (start, control0, control1, end) =
        ([0.0, 0.0], [0.25, 1.375], [0.875, -0.75], [1.0, 0.3125]);
    let mut builder = OutlineBuilder::new();
    builder.move_to(start[0], start[1]);
    builder.curve_to(
        control0[0],
        control0[1],
        control1[0],
        control1[1],
        end[0],
        end[1],
    );
    builder.close();
    let mut data = GlyphData::new();
    let offset = builder.finish(&mut data).unwrap().unwrap();

    let point = |[x, y]: [f32; 2]| Point::new(f64::from(x), f64::from(y));
    let cubic = CubicBez::new(point(start), point(control0), point(control1), point(end));
    let curves = blob_curves(data.blob(offset));
    // All but the closing line replace the cubic.
    let quadratics = &curves[..curves.len() - 1];
    assert!(quadratics.len() > 2);
    assert_eq!(curves.last().unwrap().1, [end, start, start]);
    // Rounding moves each point by at most half a unit diagonally.
    let tolerance = CUBIC_TOLERANCE + f64::from(FINEST_EM_PER_UNIT) * 0.75;
    for (_, [p0, p1, p2]) in quadratics {
        let quadratic = QuadBez::new(point(*p0), point(*p1), point(*p2));
        for step in 0..=64 {
            let sample = quadratic.eval(f64::from(step) / 64.0);
            let distance = cubic.nearest(sample, 1e-12).distance_sq.sqrt();
            assert!(distance <= tolerance, "{distance} em from the cubic");
        }
    }
}

#[test]
fn contours_share_their_end_points_bit_for_bit() {
    let mut builder = OutlineBuilder::new();
    // An open contour, and one that ends a rounding error from its start.
    builder.move_to(0.0, 0.0);
    builder.line_to(1.0, 0.0);
    builder.quad_to(1.0, 1.0, 0.0, 1.0);
    builder.move_to(2.0, 0.0);
    builder.line_to(3.0, 0.0);
    builder.line_to(3.0, 1.0);
    builder.line_to(2.000_01, 0.000_01);
    builder.close();
    let mut data = GlyphData::new();
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let blob = data.blob(offset);

    let offsets: Vec<u32> = blob_curves(blob)
        .iter()
        .map(|(offset, _)| *offset)
        .collect();
    // A line, a quadratic and a closing line, then three lines and no
    // closing line.
    assert_eq!(offsets, [0, 2, 4, 7, 9, 11]);
    let points = &blob[points_start(band_counts(blob[0]))..];
    for (contour_start, last_curve) in [(0, 4), (7, 11)] {
        assert_eq!(points[contour_start], points[last_curve + 2]);
    }
}

#[test]
fn a_glyph_beyond_the_limits_is_refused() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    let mut refuse = |draw: &dyn Fn(&mut OutlineBuilder)| {
        draw(&mut builder);
        builder.finish(&mut data).unwrap_err()
    };

    let error = refuse(&|builder| polygons(builder, &[&[[0.0, 0.0], [32.5, 0.0], [0.0, 1.0]]]));
    assert!(matches!(error, GlyphError::OutOfRange));
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let error = refuse(&|builder| {
            builder.move_to(0.0, 0.0);
            builder.quad_to(value, 0.0, 1.0, 1.0);
        });
        assert!(matches!(error, GlyphError::NotFinite));
    }
    let error = refuse(&|builder| {
        builder.move_to(0.0, 0.0);
        for step in 0..=MAX_CURVES {
            builder.line_to(step as f32 / 1024.0, 1.0);
        }
    });
    assert!(matches!(error, GlyphError::TooManyCurves));
    // Thin rectangles side by side: every horizontal band holds them all.
    let error = refuse(&|builder| {
        for column in 0..=MAX_CURVES_PER_BAND / 2 {
            let x = column as f32 / 256.0;
            polygons(
                builder,
                &[&[[x, 0.0], [x + 0.002, 0.0], [x + 0.002, 1.0], [x, 1.0]]],
            );
        }
    });
    assert!(matches!(error, GlyphError::TooManyCurvesInBand));

    // The limits themselves are fine, and the builder works after a refusal.
    polygons(
        &mut builder,
        &[&[[-32.0, -32.0], [32.0, -32.0], [32.0, 32.0]]],
    );
    assert!(builder.finish(&mut data).unwrap().is_some());
}

#[test]
fn a_segment_after_close_starts_where_the_contour_did() {
    let mut builder = OutlineBuilder::new();
    builder.move_to(0.25, 0.0);
    builder.line_to(1.0, 0.0);
    builder.line_to(1.0, 1.0);
    builder.close();
    // No move: the pen is back at (0.25, 0).
    builder.line_to(0.0, 1.0);
    builder.line_to(0.0, 0.5);
    builder.close();
    let mut data = GlyphData::new();
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let curves = blob_curves(data.blob(offset));
    assert_eq!(curves.len(), 6);
    assert_eq!(curves[3].1[0], [0.25, 0.0]);
    assert_eq!(curves[5].1[2], [0.25, 0.0]);
}

#[test]
fn an_empty_outline_draws_nothing() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    let length = data.words().len();
    assert_eq!(builder.finish(&mut data).unwrap(), None);
    builder.move_to(0.5, 0.5);
    builder.move_to(0.7, 0.5);
    builder.close();
    assert_eq!(builder.finish(&mut data).unwrap(), None);
    // A flat contour and one that rounds to a point enclose nothing.
    polygons(&mut builder, &[&[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]]);
    assert_eq!(builder.finish(&mut data).unwrap(), None);
    polygons(
        &mut builder,
        &[&[[0.0, 0.0], [0.000_01, 0.0], [0.0, 0.000_01]]],
    );
    assert_eq!(builder.finish(&mut data).unwrap(), None);
    assert_eq!(data.words().len(), length);

    let (_, font, _) = &test_fonts()[0];
    let space = font.charmap().map(' ').unwrap();
    let result = prepare_outline(font, space, &[], None, 0.0, &mut builder, &mut data);
    assert_eq!(result.unwrap(), None);
}

#[test]
fn the_builder_is_empty_after_finishing() {
    let mut builder = OutlineBuilder::new();
    let mut data = GlyphData::new();
    let triangle: &[[f32; 2]] = &[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]];
    polygons(&mut builder, &[triangle]);
    let first = builder.finish(&mut data).unwrap().unwrap();
    builder.line_to(f32::NAN, 0.0);
    assert!(builder.finish(&mut data).is_err());
    polygons(&mut builder, &[triangle]);
    let second = builder.finish(&mut data).unwrap().unwrap();
    let length = (second - first) as usize;
    assert_eq!(data.blob(first)[..length], data.blob(second)[..length]);
}
