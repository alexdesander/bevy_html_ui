//! Helpers that build, read and compare blobs.

use crate::render::glyph::{
    ATLAS_PAGE_SIZE, GlyphData, GlyphError, OutlineBuilder, bounds,
    format::{
        BITMAP, BITMAP_PAGE_SHIFT, PAINT_EXTEND_SHIFT, PAINT_STOPS_SHIFT, band_counts,
        points_start, unpack,
    },
    outline::polygons,
    reference::{coverage, coverage_unbanded},
    validate::{OutlineValidator, listed_curves},
};

/// Asserts that `result` refuses a blob for breaking `rule`.
#[track_caller]
pub(crate) fn assert_invalid<T: std::fmt::Debug>(result: Result<T, GlyphError>, rule: &str) {
    match result {
        Err(GlyphError::InvalidBlob(broken)) => assert_eq!(broken, rule),
        other => panic!("expected {rule:?}, got {other:?}"),
    }
}

/// Asserts that banded and unbanded coverage agree, at each of `sizes` pixels
/// per em.
///
/// The samples are a grid of `steps` × `steps` over `blob` and two pixels
/// around it, which does not line up with the unit grid.
#[track_caller]
pub(crate) fn assert_banded_is_unbanded(blob: &[u32], case: &str, sizes: &[f32], steps: u32) {
    let [min_x, min_y, max_x, max_y] = bounds(blob);
    for &pixels_per_em in sizes {
        let pixel = 1.0 / pixels_per_em;
        for row in 0..=steps {
            for column in 0..=steps {
                let x = min_x - 2.0 * pixel
                    + (max_x - min_x + 4.0 * pixel) * column as f32 / (steps as f32 + 0.37);
                let y = min_y - 2.0 * pixel
                    + (max_y - min_y + 4.0 * pixel) * row as f32 / (steps as f32 + 0.29);
                let banded = coverage(blob, [x, y], [pixel; 2]);
                let unbanded = coverage_unbanded(blob, [x, y], [pixel; 2]);
                assert!(
                    (banded - unbanded).abs() <= 1e-4,
                    "{case} at {pixels_per_em} ppem, ({x}, {y}): {banded} banded, \
                     {unbanded} unbanded"
                );
            }
        }
    }
}

/// Every curve of a validated blob in em, with its list entry (the
/// offset of its first point word in the point area), in entry order.
pub(crate) fn blob_curves(blob: &[u32]) -> Vec<(u32, [[f32; 2]; 3])> {
    let points_start = points_start(band_counts(blob[0]));
    let em_per_unit = f32::from_bits(blob[1]);
    listed_curves(blob)
        .into_iter()
        .map(|entry| {
            let points = [0, 1, 2].map(|point| {
                unpack(blob[points_start + entry as usize + point])
                    .map(|unit| f32::from(unit) * em_per_unit)
            });
            (entry, points)
        })
        .collect()
}

/// The words of the outline blob at `offset`, and no more.
pub(crate) fn outline_words(data: &GlyphData, offset: u32) -> &[u32] {
    let blob = data.blob(offset);
    &blob[..OutlineValidator::default().length(blob).unwrap()]
}

/// Appends the outline blob of closed polygons, given by their corners in em,
/// and returns its offset.
pub(crate) fn polygon_blob(data: &mut GlyphData, contours: &[&[[f32; 2]]]) -> u32 {
    let mut builder = OutlineBuilder::new();
    polygons(&mut builder, contours);
    builder.finish(data).unwrap().unwrap()
}

/// A valid paint blob whose affine is the identity.
pub(crate) fn paint_blob(
    kind: u32,
    extend: u32,
    parameters: [f32; 4],
    mask: u32,
    stops: &[(f32, [f32; 4])],
) -> Vec<u32> {
    let mut blob =
        vec![kind | extend << PAINT_EXTEND_SHIFT | (stops.len() as u32) << PAINT_STOPS_SHIFT];
    blob.extend([1.0, 0.0, 0.0, 0.0, 1.0, 0.0f32].map(f32::to_bits));
    blob.extend(parameters.map(f32::to_bits));
    blob.push(mask);
    for (offset, color) in stops {
        blob.push(offset.to_bits());
        blob.extend(color.map(f32::to_bits));
    }
    GlyphData::new().push_paint(&blob).unwrap();
    blob
}

pub(crate) const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
pub(crate) const WHITE: [f32; 4] = [1.0; 4];

/// Opaque gray of `level`.
pub(crate) fn gray(level: f32) -> [f32; 4] {
    [level, level, level, 1.0]
}

/// A bitmap blob on page 1: the em square onto the 64 × 64 texels at
/// (8, 8).
pub(crate) fn bitmap_blob() -> Vec<u32> {
    let texels = 64.0 / ATLAS_PAGE_SIZE as f32;
    let corner = 8.0 / ATLAS_PAGE_SIZE as f32;
    let mut blob = vec![BITMAP | 1 << BITMAP_PAGE_SHIFT, 0];
    blob.extend([0.0, 0.0, 1.0, 1.0, texels, -texels, corner, corner + texels].map(f32::to_bits));
    blob
}

/// Asserts that `actual` and `expected` differ by at most `tolerance` in
/// every component.
#[track_caller]
pub(crate) fn assert_near(actual: &[f32], expected: &[f32], tolerance: f32, case: &str) {
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() <= tolerance),
        "{case}: {actual:?}, expected {expected:?}"
    );
}
