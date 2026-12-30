//! Rounds the points of an outline to units that fit in 16 bits.

use std::iter;

use super::contours::Contours;
use crate::render::glyph::{
    GlyphError,
    bands::Curve,
    format::{COARSEST_EM_PER_UNIT, FINEST_EM_PER_UNIT, MAX_CURVES, pack},
};

/// An outline in units, as a blob stores it.
#[derive(Clone, Debug, Default)]
pub(super) struct Quantized {
    /// The size of a unit in em, a power of two.
    pub(super) em_per_unit: f32,
    /// The point area of the blob.
    pub(super) point_words: Vec<u32>,
    /// The curves, by ascending offset in the point area.
    pub(super) curves: Vec<Curve>,
}

impl Quantized {
    /// Replaces the outline by `contours`.
    ///
    /// Closes each contour. Leaves out curves whose points are all the same
    /// after rounding, and contours that have no curve left.
    ///
    /// # Errors
    /// If a point does not fit in 16 bits or there are too many curves.
    pub(super) fn fill(&mut self, contours: &Contours) -> Result<(), GlyphError> {
        let units_per_em = units_per_em(contours.used_points())?;
        self.em_per_unit = 1.0 / units_per_em;
        self.point_words.clear();
        self.curves.clear();
        for range in contours.ranges() {
            self.add_contour(&contours.points[range], units_per_em)?;
        }
        Ok(())
    }

    fn add_contour(&mut self, points: &[[f32; 2]], units_per_em: f32) -> Result<(), GlyphError> {
        let quantize = |point: [f32; 2]| point.map(|value| (value * units_per_em).round() as i16);
        let first_word = self.point_words.len();
        let start = quantize(points[0]);
        self.point_words.push(pack(start));
        let (segments, _) = points[1..].as_chunks::<2>();
        let end = quantize(points[points.len() - 1]);
        let closing_line = (end != start).then_some([start; 2]);
        let mut current = start;
        for [control, end] in segments
            .iter()
            .map(|segment| segment.map(quantize))
            .chain(closing_line)
        {
            if current == control && control == end {
                continue;
            }
            if self.curves.len() == MAX_CURVES {
                return Err(GlyphError::TooManyCurves);
            }
            let first = (self.point_words.len() - 1) as u32;
            self.curves.push(Curve::new(first, [current, control, end]));
            self.point_words.extend([pack(control), pack(end)]);
            current = end;
        }
        if self.point_words.len() == first_word + 1 {
            self.point_words.truncate(first_word);
        }
        Ok(())
    }
}

/// The units per em for an outline with these points: the largest power of two
/// in the range of the format with which every coordinate fits in an `i16`.
fn units_per_em(points: &[[f32; 2]]) -> Result<f32, GlyphError> {
    let extent = points
        .as_flattened()
        .iter()
        .fold(0.0f32, |extent, value| extent.max(value.abs()));
    let coarsest = 1.0 / COARSEST_EM_PER_UNIT;
    iter::successors(Some(1.0 / FINEST_EM_PER_UNIT), |&units_per_em| {
        (units_per_em > coarsest).then_some(units_per_em * 0.5)
    })
    .find(|units_per_em| extent * units_per_em <= f32::from(i16::MAX))
    .ok_or(GlyphError::OutOfRange)
}
