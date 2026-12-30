//! The rules of outline blobs.

use super::{invalid, is_ordered};
use crate::render::glyph::{
    GlyphError,
    bands::{self, Curve, point_bounds},
    format::{
        BITMAP, BandList, COARSEST_EM_PER_UNIT, FINEST_EM_PER_UNIT, HEADER_AXES, HEADER_WORDS,
        HORIZONTAL_BANDS_SHIFT, MAX_BANDS, MAX_CURVES, MAX_CURVES_PER_BAND, VERTICAL_BANDS_SHIFT,
        band_counts, bounds, list, points_start, unpack,
    },
};

/// What the header and the band headers of an outline blob say.
pub(super) struct Header {
    /// The number of bands, by the axis that indexes them.
    pub(super) counts: [usize; 2],
    pub(super) em_per_unit: f32,
    /// The bounding box in em.
    pub(super) min: [f32; 2],
    pub(super) max: [f32; 2],
    /// The band scale and offset of each axis.
    pub(super) transforms: [[f32; 2]; 2],
    /// Where the band headers end and the point area starts.
    pub(super) points_start: usize,
    /// How many curves can start in the point area, which ends before the
    /// word of the first list entry.
    pub(super) area: usize,
    /// The index after the last entry of all lists.
    pub(super) lists_end: usize,
}

impl Header {
    /// Checks the header and the band headers of an outline blob.
    pub(super) fn read(blob: &[u32]) -> Result<Self, GlyphError> {
        let Some(header) = blob.get(..HEADER_WORDS) else {
            return invalid("the blob is shorter than its header");
        };
        let counts = read_band_counts(header[0])?;
        let em_per_unit = read_em_per_unit(header[1])?;
        let [min_x, min_y, max_x, max_y] = bounds(header);
        let (min, max) = ([min_x, min_y], [max_x, max_y]);
        let float = |index: usize| f32::from_bits(header[index]);
        let transforms = [0, 1].map(|axis| [float(6 + axis), float(8 + axis)]);
        for axis in 0..2 {
            check_transform(min[axis], max[axis], transforms[axis], counts[axis])?;
        }

        let points_start = points_start(counts);
        let Some(headers) = blob.get(HEADER_WORDS..points_start) else {
            return invalid("the blob is shorter than its band headers");
        };
        let (mut lists_start, mut lists_end) = (usize::MAX, 0);
        for &header in headers {
            let list = BandList::from_header(header);
            if list.count > MAX_CURVES_PER_BAND {
                return invalid("a band holds more curves than the limit");
            }
            if list.first < 2 * points_start || list.end() > 2 * blob.len() {
                return invalid("a band list is out of range");
            }
            lists_start = lists_start.min(list.first);
            lists_end = lists_end.max(list.end());
        }
        // The three point words of a curve come before the word of the first
        // list entry.
        let area = (lists_start / 2)
            .saturating_sub(points_start + 2)
            .min(3 * MAX_CURVES);
        Ok(Self {
            counts,
            em_per_unit,
            min,
            max,
            transforms,
            points_start,
            area,
            lists_end,
        })
    }

    /// Checks that the bounding box is that of `points`, the point words.
    pub(super) fn check_bounds(&self, points: &[u32]) -> Result<(), GlyphError> {
        let (min, max) = point_bounds(points);
        for axis in 0..2 {
            if f32::from(min[axis]) * self.em_per_unit != self.min[axis]
                || f32::from(max[axis]) * self.em_per_unit != self.max[axis]
            {
                return invalid("the bounds are not those of the points");
            }
        }
        Ok(())
    }

    /// The first and the last band along `axis` that must list `curve`.
    pub(super) fn band_range(&self, curve: &Curve, axis: usize) -> (usize, usize) {
        bands::band_range(
            curve.min[axis],
            curve.max[axis],
            self.em_per_unit,
            self.transforms[axis],
            self.counts[axis],
        )
    }

    /// The length of the blob in words. It ends with the word of its last
    /// list entry.
    pub(super) fn blob_length(&self) -> usize {
        self.lists_end.div_ceil(2)
    }
}

/// Checks the first word and reads the number of bands per axis.
fn read_band_counts(flags: u32) -> Result<[usize; 2], GlyphError> {
    if flags & BITMAP != 0 {
        return invalid("the blob is a bitmap");
    }
    if flags & !(0xFF << HORIZONTAL_BANDS_SHIFT | 0xFF << VERTICAL_BANDS_SHIFT) != 0 {
        return invalid("reserved flag bits are set");
    }
    let counts = band_counts(flags);
    if counts.iter().any(|&count| count > MAX_BANDS) {
        return invalid("a band count is beyond the limit");
    }
    Ok(counts)
}

fn read_em_per_unit(word: u32) -> Result<f32, GlyphError> {
    let em_per_unit = f32::from_bits(word);
    // The mantissa of a power of two is zero.
    if !(em_per_unit.is_normal() && em_per_unit > 0.0 && word & 0x7F_FFFF == 0) {
        return invalid("em per unit is not a power of two");
    }
    if !(FINEST_EM_PER_UNIT..=COARSEST_EM_PER_UNIT).contains(&em_per_unit) {
        return invalid("em per unit is outside the quantization range");
    }
    Ok(em_per_unit)
}

/// Checks that the band transform of an axis maps the bounding box onto the
/// bands.
fn check_transform(
    min: f32,
    max: f32,
    [scale, offset]: [f32; 2],
    count: usize,
) -> Result<(), GlyphError> {
    if !is_ordered(min, max) {
        return invalid("the bounds are not finite and ordered");
    }
    if !(scale.is_finite() && scale > 0.0 && offset.is_finite()) {
        return invalid("the band transform is not finite and positive");
    }
    // A sixteenth of the band overlap, in bands.
    let tolerance = scale / 16384.0;
    if (min * scale + offset).abs() > tolerance
        || (max * scale + offset - count as f32).abs() > tolerance
    {
        return invalid("the band transform does not map the bounds onto the bands");
    }
    Ok(())
}

/// A point word that no list entry names.
const UNLISTED: u32 = u32::MAX;

/// A point word that some list entry names.
const LISTED: u32 = u32::MAX - 1;

/// Checks outline blobs. It keeps its buffers between blobs.
#[derive(Clone, Debug, Default)]
pub(in crate::render::glyph) struct OutlineValidator {
    /// Per word of the point area, the index of the curve that starts there.
    /// Until the curves are collected, [`LISTED`] or [`UNLISTED`].
    curve_at: Vec<u32>,
    /// The curves, by ascending offset.
    curves: Vec<Curve>,
    /// Per curve, the band whose list last named it.
    seen: Vec<u32>,
}

impl OutlineValidator {
    /// Validates an outline blob and returns its length in words.
    ///
    /// The checks take time in proportion to the points and list entries.
    pub(in crate::render::glyph) fn length(&mut self, blob: &[u32]) -> Result<usize, GlyphError> {
        let header = Header::read(blob)?;
        let listed = self.mark_listed_curves(blob, &header)?;
        let points = self.collect_curves(&blob[header.points_start..], listed)?;
        header.check_bounds(points)?;

        self.seen.clear();
        self.seen.resize(self.curves.len(), UNLISTED);
        let mut headers = blob[HEADER_WORDS..header.points_start].iter();
        for axis in HEADER_AXES {
            let headers = headers.by_ref().take(header.counts[axis]);
            self.check_lists(blob, &header, axis, headers)?;
        }
        Ok(header.blob_length())
    }

    /// Marks in `curve_at` where the curves that some list names start, and
    /// returns how many they are.
    ///
    /// These are all curves of the glyph, as only a point is parallel to both
    /// rays, so every curve is in some band.
    fn mark_listed_curves(&mut self, blob: &[u32], header: &Header) -> Result<usize, GlyphError> {
        self.curve_at.clear();
        self.curve_at.resize(header.area, UNLISTED);
        let mut entries = 0;
        let mut listed = 0;
        for &band in &blob[HEADER_WORDS..header.points_start] {
            entries += BandList::from_header(band).count;
            for entry in list(blob, band) {
                let Some(slot) = self.curve_at.get_mut(entry as usize) else {
                    return invalid("a list entry points outside the point area");
                };
                if *slot == UNLISTED {
                    *slot = LISTED;
                    listed += 1;
                }
            }
        }
        if entries == 0 {
            return invalid("the glyph has no curves");
        }
        if listed > MAX_CURVES {
            return invalid("the glyph has more curves than the limit");
        }
        Ok(listed)
    }

    /// Reads the `listed` curves into `curves` and notes their indices in
    /// `curve_at`. Returns the point words that they use.
    ///
    /// `points` starts with the point area. The contours must tile it: each is
    /// a run of curves two words apart, is closed, and starts right after the
    /// last point of the one before.
    fn collect_curves<'a>(
        &mut self,
        points: &'a [u32],
        listed: usize,
    ) -> Result<&'a [u32], GlyphError> {
        self.curves.clear();
        let mut position = 0;
        while self.curves.len() < listed {
            let start = position;
            if self.curve_at.get(start) != Some(&LISTED) {
                return invalid("the point area has words no curve uses");
            }
            loop {
                self.curve_at[position] = self.curves.len() as u32;
                let control_points = [0, 1, 2].map(|point| unpack(points[position + point]));
                self.curves
                    .push(Curve::new(position as u32, control_points));
                if self.curve_at.get(position + 2) != Some(&LISTED) {
                    break;
                }
                position += 2;
            }
            let last_point = position + 2;
            if points[start] != points[last_point] {
                return invalid("a contour is not closed");
            }
            position = last_point + 1;
        }
        Ok(&points[..position])
    }

    /// Checks the lists of the bands along `axis`: sorted, without repeats and
    /// with exactly the curves that reach into the band.
    fn check_lists<'a>(
        &mut self,
        blob: &[u32],
        header: &Header,
        axis: usize,
        bands: impl Iterator<Item = &'a u32>,
    ) -> Result<(), GlyphError> {
        let along_ray = 1 - axis;
        let mut entries = 0;
        for (band, &band_header) in bands.enumerate() {
            // Tells this band from all others of the blob.
            let mark = (axis * MAX_BANDS + band) as u32;
            entries += BandList::from_header(band_header).count;
            let mut previous = i16::MAX;
            for entry in list(blob, band_header) {
                let index = self.curve_at[entry as usize] as usize;
                let curve = &self.curves[index];
                if curve.is_parallel(axis) {
                    return invalid("a band holds a line parallel to its ray");
                }
                if curve.max[along_ray] > previous {
                    return invalid("a band list is not sorted");
                }
                previous = curve.max[along_ray];
                let (first, last) = header.band_range(curve, axis);
                if band < first || band > last {
                    return invalid("a band holds a curve outside it");
                }
                if self.seen[index] == mark {
                    return invalid("a band holds a curve twice");
                }
                self.seen[index] = mark;
            }
        }
        // Each entry names another curve of its band, so the lists are
        // complete when there are as many entries as bands the curves span.
        let spanned: usize = self
            .curves
            .iter()
            .filter(|curve| !curve.is_parallel(axis))
            .map(|curve| {
                let (first, last) = header.band_range(curve, axis);
                last + 1 - first
            })
            .sum();
        if entries != spanned {
            return invalid("a band is missing a curve");
        }
        Ok(())
    }
}
