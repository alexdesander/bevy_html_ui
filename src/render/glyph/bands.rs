//! Which curves each band of an outline lists.
//!
//! The outline builder and the validator share this file, so both place
//! curves exactly where the shader looks for them.
//!
//! Horizontal bands are indexed by y (`axis` 1) and serve the horizontal ray
//! of a sample. Vertical bands are indexed by x (`axis` 0) and serve the
//! vertical ray. A line parallel to the ray of a band never crosses it, so it
//! is left out.

use std::cmp::Reverse;

use super::{
    GlyphError,
    format::{MAX_BANDS, MAX_CURVES_PER_BAND, unpack},
};

/// How far, in em, the curve list of a band reaches beyond the band on both
/// sides.
const BAND_OVERLAP: f32 = 1.0 / 1024.0;

/// A quantized curve: where its points are, and the bounds of its control
/// points in units.
#[derive(Clone, Copy, Debug)]
pub(super) struct Curve {
    /// The offset of its first point word in the point area.
    pub(super) first: u32,
    pub(super) min: [i16; 2],
    pub(super) max: [i16; 2],
}

impl Curve {
    /// The curve whose first point word is at `first` and whose control
    /// points, in units, are `points`.
    pub(super) fn new(first: u32, points: [[i16; 2]; 3]) -> Self {
        let [a, b, c] = points;
        Self {
            first,
            min: [0, 1].map(|axis| a[axis].min(b[axis]).min(c[axis])),
            max: [0, 1].map(|axis| a[axis].max(b[axis]).max(c[axis])),
        }
    }

    /// Whether it is a straight line parallel to the ray of the bands indexed
    /// by `axis`.
    pub(super) fn is_parallel(&self, axis: usize) -> bool {
        self.min[axis] == self.max[axis]
    }
}

/// The min and max, in units, of the points of a nonempty run of point words.
pub(super) fn point_bounds(words: &[u32]) -> ([i16; 2], [i16; 2]) {
    let mut min = unpack(words[0]);
    let mut max = min;
    for &word in words {
        let point = unpack(word);
        for axis in 0..2 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    (min, max)
}

/// The number of bands of an axis: one per curve that is not parallel to the
/// ray, from 1 to [`MAX_BANDS`].
///
/// This costs nothing to choose. Measured on whole fonts, a fragment visits
/// fewer curves with it than with the number that keeps the fullest band
/// smallest, for somewhat larger blobs.
pub(super) fn band_count(curves: &[Curve], axis: usize) -> usize {
    let crossing = curves.iter().filter(|curve| !curve.is_parallel(axis));
    crossing.take(MAX_BANDS).count().max(1)
}

/// The scale and offset that map `min..max` onto `0..count`: the bands of an
/// axis are equally thick and together cover the bounding box.
pub(super) fn transform(min: f32, max: f32, count: usize) -> [f32; 2] {
    let scale = count as f32 / (max - min);
    [scale, -min * scale]
}

/// The first and the last band whose list holds a curve that spans
/// `low..=high` units along the axis of the bands.
///
/// The bands are found as the shader finds them, for the span of the curve
/// widened by [`BAND_OVERLAP`]. `transform` is the scale and offset of the
/// axis, and `count` its number of bands.
pub(super) fn band_range(
    low: i16,
    high: i16,
    em_per_unit: f32,
    transform: [f32; 2],
    count: usize,
) -> (usize, usize) {
    let [scale, offset] = transform;
    let index = |em: f32| ((em * scale + offset) as i32).clamp(0, count as i32 - 1) as usize;
    (
        index(f32::from(low) * em_per_unit - BAND_OVERLAP),
        index(f32::from(high) * em_per_unit + BAND_OVERLAP),
    )
}

/// Fills `lists[band]` with the indices of the curves of each band of an
/// axis. More lists than `count` are left as they are.
///
/// The curves are sorted by descending max coordinate along the ray, so the
/// shader can stop at the first curve behind the sample.
///
/// # Errors
/// If a band holds more than [`MAX_CURVES_PER_BAND`] curves.
pub(super) fn fill_lists(
    curves: &[Curve],
    axis: usize,
    em_per_unit: f32,
    transform: [f32; 2],
    count: usize,
    lists: &mut Vec<Vec<u32>>,
) -> Result<(), GlyphError> {
    if lists.len() < count {
        lists.resize_with(count, Vec::new);
    }
    let lists = &mut lists[..count];
    for list in &mut *lists {
        list.clear();
    }
    for (index, curve) in curves.iter().enumerate() {
        if curve.is_parallel(axis) {
            continue;
        }
        let (low, high) = (curve.min[axis], curve.max[axis]);
        let (first, last) = band_range(low, high, em_per_unit, transform, count);
        for list in &mut lists[first..=last] {
            list.push(index as u32);
        }
    }
    if lists.iter().any(|list| list.len() > MAX_CURVES_PER_BAND) {
        return Err(GlyphError::TooManyCurvesInBand);
    }
    let along_ray = 1 - axis;
    for list in lists {
        list.sort_unstable_by_key(|&index| (Reverse(curves[index as usize].max[along_ray]), index));
    }
    Ok(())
}
