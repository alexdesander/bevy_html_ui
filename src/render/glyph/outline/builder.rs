//! The pen that collects an outline and turns it into a blob.

use std::mem;

use kurbo::{CubicBez, Point};
use skrifa::outline::OutlinePen;

use super::{
    Outline, blob::BlobWriter, contours::Contours, embolden::embolden, quantize::Quantized,
};
use crate::render::glyph::{
    GlyphData, GlyphError,
    format::{MAX_COORDINATE, MAX_CURVES},
};

/// The largest distance, in em, between a cubic curve and the quadratic
/// curves that replace it.
pub(super) const CUBIC_TOLERANCE: f64 = 1.0 / 4096.0;

/// The most quadratic curves that one cubic curve may turn into.
pub(in crate::render::glyph) const MAX_QUADRATICS_PER_CUBIC: usize = 64;

/// Collects an outline as an [`OutlinePen`], and turns it into an outline blob
/// with [`finish`](Self::finish).
///
/// Coordinates are in em, y up. Contours close themselves. The pen checks
/// every point against the limits as it comes. After the first error it
/// ignores everything until `finish` reports the error.
///
/// `finish` leaves the builder empty and keeps its allocations, so one builder
/// serves any number of glyphs.
#[derive(Clone, Debug)]
pub(crate) struct OutlineBuilder {
    /// Pen coordinates are multiplied by this to get em.
    pub(super) scale: f32,
    /// The first error.
    error: Option<GlyphError>,
    contours: Contours,

    // Scratch space, kept between glyphs.
    /// The points as drawn, while an emboldened copy is tried.
    plain: Vec<[f32; 2]>,
    quantized: Quantized,
    writer: BlobWriter,
}

impl Default for OutlineBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl OutlinePen for OutlineBuilder {
    fn move_to(&mut self, x: f32, y: f32) {
        if let Some([start]) = self.check([[x, y]]) {
            self.contours.move_to(start);
        }
    }

    fn line_to(&mut self, x: f32, y: f32) {
        if let Some([end]) = self.check([[x, y]]) {
            self.segment(end, end);
        }
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        if let Some([control, end]) = self.check([[cx0, cy0], [x, y]]) {
            self.segment(control, end);
        }
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let Some([control0, control1, end]) = self.check([[cx0, cy0], [cx1, cy1], [x, y]]) else {
            return;
        };
        let start = self.contours.pen();
        let point = |[x, y]: [f32; 2]| Point::new(f64::from(x), f64::from(y));
        let cubic = CubicBez::new(point(start), point(control0), point(control1), point(end));
        for (index, (_, _, quadratic)) in cubic.to_quads(CUBIC_TOLERANCE).enumerate() {
            if index == MAX_QUADRATICS_PER_CUBIC {
                self.error = Some(GlyphError::TooManyQuadratics);
                return;
            }
            let control = [quadratic.p1.x as f32, quadratic.p1.y as f32];
            self.segment(control, [quadratic.p2.x as f32, quadratic.p2.y as f32]);
        }
        // The last quadratic ends exactly where the cubic does.
        *self.contours.points.last_mut().unwrap() = end;
    }

    fn close(&mut self) {
        self.contours.close();
    }
}

impl OutlineBuilder {
    /// Creates an empty builder that takes coordinates in em.
    pub(crate) fn new() -> Self {
        Self {
            scale: 1.0,
            error: None,
            contours: Contours::default(),
            plain: Vec::new(),
            quantized: Quantized::default(),
            writer: BlobWriter::default(),
        }
    }

    /// Turns the outline drawn so far into a blob and appends it to `data`.
    ///
    /// Returns the offset of the blob, or `None` when the outline encloses
    /// nothing. The builder is empty afterwards, whatever the result.
    ///
    /// # Errors
    /// If a point was not finite or too far out, or the glyph is beyond
    /// another limit.
    pub(crate) fn finish(&mut self, data: &mut GlyphData) -> Result<Option<u32>, GlyphError> {
        let outline = self.finish_emboldened(data, [0.0; 2])?;
        Ok(outline.map(|outline| outline.offset))
    }

    /// Like [`finish`](Self::finish), with the outline made `amount` em wider
    /// (x) and taller (y), half on each side.
    ///
    /// Amounts that are not finite, are negative or are both 0 count as none.
    /// An emboldened outline that is degenerate or beyond the limits is drawn
    /// plain.
    pub(super) fn finish_emboldened(
        &mut self,
        data: &mut GlyphData,
        amount: [f32; 2],
    ) -> Result<Option<Outline>, GlyphError> {
        let result = self.build(data, amount);
        self.clear();
        result
    }

    /// Empties the builder and sets the scale of the pen back to em.
    pub(super) fn clear(&mut self) {
        self.scale = 1.0;
        self.error = None;
        self.contours.clear();
    }

    /// Converts pen coordinates to em.
    ///
    /// Returns `None` once there is an error, and records one for a point
    /// beyond the limits.
    fn check<const N: usize>(&mut self, points: [[f32; 2]; N]) -> Option<[[f32; 2]; N]> {
        if self.error.is_some() {
            return None;
        }
        let points = points.map(|point| point.map(|value| value * self.scale));
        if let Some(&value) = points
            .as_flattened()
            .iter()
            .find(|&&value| !in_range(value))
        {
            self.error = Some(if value.is_finite() {
                GlyphError::OutOfRange
            } else {
                GlyphError::NotFinite
            });
            return None;
        }
        Some(points)
    }

    /// Adds a quadratic segment from the position of the pen.
    fn segment(&mut self, control: [f32; 2], end: [f32; 2]) {
        self.contours.pen();
        if self.contours.segment_count() == MAX_CURVES {
            self.error = Some(GlyphError::TooManyCurves);
            return;
        }
        self.contours.segment(control, end);
    }

    fn build(
        &mut self,
        data: &mut GlyphData,
        amount: [f32; 2],
    ) -> Result<Option<Outline>, GlyphError> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        if is_growth(amount) {
            self.plain.clone_from(&self.contours.points);
            if embolden(&mut self.contours, amount.map(|value| value / 2.0))
                && let Ok(Some(offset)) = self.append_blob(data)
            {
                return Ok(Some(Outline {
                    offset,
                    emboldened: true,
                }));
            }
            mem::swap(&mut self.contours.points, &mut self.plain);
        }
        let offset = self.append_blob(data)?;
        Ok(offset.map(|offset| Outline {
            offset,
            emboldened: false,
        }))
    }

    /// Appends the blob of the contours as they are, if they enclose
    /// anything.
    fn append_blob(&mut self, data: &mut GlyphData) -> Result<Option<u32>, GlyphError> {
        self.quantized.fill(&self.contours)?;
        match self.writer.write(&self.quantized)? {
            Some(blob) => data.push(blob).map(Some),
            None => Ok(None),
        }
    }
}

/// Whether an outline can be made wider and taller by `amount`.
fn is_growth(amount: [f32; 2]) -> bool {
    amount
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
        && amount.iter().any(|value| *value > 0.0)
}

/// Whether a coordinate is finite and within ±[`MAX_COORDINATE`] em.
pub(in crate::render::glyph) fn in_range(value: f32) -> bool {
    value.is_finite() && value.abs() <= MAX_COORDINATE
}

/// Draws closed polygons, given by their corners in em, into a builder.
pub(in crate::render::glyph) fn polygons(builder: &mut OutlineBuilder, polygons: &[&[[f32; 2]]]) {
    for corners in polygons {
        builder.move_to(corners[0][0], corners[0][1]);
        for corner in &corners[1..] {
            builder.line_to(corner[0], corner[1]);
        }
        builder.close();
    }
}
