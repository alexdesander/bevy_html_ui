//! How curves are sorted into bands.

use crate::render::glyph::{
    GlyphError,
    bands::{Curve, band_count, band_range, fill_lists, point_bounds, transform},
    format::{MAX_BANDS, MAX_CURVES_PER_BAND, band_counts, band_flags},
};

const UNIT: f32 = 1.0 / 1024.0;

/// A curve spanning `low..=high` units in y and 0..=1 units in x.
fn vertical(low: i16, high: i16) -> Curve {
    Curve {
        first: 0,
        min: [0, low],
        max: [1, high],
    }
}

#[test]
fn separate_curves_get_bands_of_their_own() {
    let curves: Vec<_> = (0..4)
        .map(|band| vertical(band * 256 + 16, band * 256 + 200))
        .collect();
    assert_eq!(band_count(&curves, 1), 4);
    let mut lists = Vec::new();
    fill_lists(&curves, 1, UNIT, transform(0.0, 1.0, 4), 4, &mut lists).unwrap();
    for (band, list) in lists.iter().enumerate() {
        assert_eq!(list, &[band as u32]);
    }
}

#[test]
fn an_axis_has_a_band_per_curve_across_its_ray_up_to_the_limit() {
    let horizontal = Curve {
        first: 0,
        min: [0, 5],
        max: [9, 5],
    };
    // Lines parallel to the ray do not count, but there is always a band.
    assert_eq!(band_count(&[], 1), 1);
    assert_eq!(band_count(&[horizontal; 3], 1), 1);
    assert_eq!(band_count(&[horizontal; 3], 0), 3);
    let mut curves = vec![horizontal; 5];
    curves.extend([vertical(0, 1024); 2]);
    assert_eq!(band_count(&curves, 1), 2);
    assert_eq!(band_count(&curves, 0), 7);
    for count in [MAX_BANDS - 1, MAX_BANDS, MAX_BANDS + 1, 1000] {
        let curves = vec![vertical(0, 1024); count];
        assert_eq!(band_count(&curves, 1), count.min(MAX_BANDS));
    }
}

#[test]
fn a_curve_is_bounded_by_its_control_points() {
    let curve = Curve::new(6, [[3, -1], [-7, 4], [2, 9]]);
    assert_eq!((curve.first, curve.min, curve.max), (6, [-7, -1], [3, 9]));
    let words =
        [[3i16, -1], [-7, 4], [2, 9]].map(|[x, y]| u32::from(x as u16) | u32::from(y as u16) << 16);
    assert_eq!(point_bounds(&words), ([-7, -1], [3, 9]));
}

#[test]
fn band_counts_round_trip_through_the_flags() {
    for counts in [[1, 1], [1, MAX_BANDS], [MAX_BANDS, 7], [MAX_BANDS; 2]] {
        assert_eq!(band_counts(band_flags(counts)), counts);
    }
}

#[test]
fn a_curve_reaches_into_the_neighboring_band_by_the_overlap() {
    let transform = transform(0.0, 1.0, 2);
    // Ends exactly on the boundary between the two bands.
    assert_eq!(band_range(0, 512, UNIT, transform, 2), (0, 1));
    // Ends a little more than the overlap before it.
    assert_eq!(band_range(0, 510, UNIT, transform, 2), (0, 0));
    // Starts on the boundary, and a little more than the overlap after it.
    assert_eq!(band_range(512, 1024, UNIT, transform, 2), (0, 1));
    assert_eq!(band_range(514, 1024, UNIT, transform, 2), (1, 1));
}

#[test]
fn lists_run_by_descending_max_across_the_axis() {
    let curves = [
        Curve {
            first: 0,
            min: [0, 0],
            max: [5, 10],
        },
        Curve {
            first: 2,
            min: [0, 0],
            max: [9, 10],
        },
        Curve {
            first: 4,
            min: [3, 3],
            max: [3, 3],
        },
        Curve {
            first: 6,
            min: [0, 0],
            max: [7, 10],
        },
    ];
    let mut lists = Vec::new();
    fill_lists(
        &curves,
        1,
        UNIT,
        transform(0.0, 10.0 * UNIT, 1),
        1,
        &mut lists,
    )
    .unwrap();
    // The third curve is a point, parallel to every ray.
    assert_eq!(lists[0], [1, 3, 0]);
}

#[test]
fn too_many_overlapping_curves_are_refused() {
    let mut lists = Vec::new();
    let fill = |curves: &[Curve], lists: &mut Vec<Vec<u32>>| {
        let count = band_count(curves, 1);
        fill_lists(curves, 1, UNIT, transform(0.0, 1.0, count), count, lists)
    };
    let curves = vec![vertical(0, 1024); MAX_CURVES_PER_BAND];
    fill(&curves, &mut lists).unwrap();
    assert_eq!(lists[0].len(), MAX_CURVES_PER_BAND);
    let curves = vec![vertical(0, 1024); MAX_CURVES_PER_BAND + 1];
    assert!(matches!(
        fill(&curves, &mut lists),
        Err(GlyphError::TooManyCurvesInBand)
    ));
}
