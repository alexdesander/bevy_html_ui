//! Writes an outline blob: its header, its points and its band lists.

use super::quantize::Quantized;
use crate::render::glyph::{
    GlyphError,
    bands::{self, Curve},
    format::{BandList, HEADER_AXES, HEADER_WORDS, band_flags, points_start},
};

/// Writes outline blobs. It keeps its buffers between glyphs.
#[derive(Clone, Debug, Default)]
pub(super) struct BlobWriter {
    blob: Vec<u32>,
    /// The indices of the curves of each band of one axis.
    lists: Vec<Vec<u32>>,
}

impl BlobWriter {
    /// The blob of `outline`, or `None` if it encloses nothing.
    ///
    /// # Errors
    /// If a band would hold too many curves.
    pub(super) fn write(&mut self, outline: &Quantized) -> Result<Option<&[u32]>, GlyphError> {
        if outline.point_words.is_empty() {
            return Ok(None);
        }
        let (min, max) = bands::point_bounds(&outline.point_words);
        if min[0] == max[0] || min[1] == max[1] {
            return Ok(None);
        }

        let em_per_unit = outline.em_per_unit;
        let min = min.map(|value| f32::from(value) * em_per_unit);
        let max = max.map(|value| f32::from(value) * em_per_unit);
        let counts = [0, 1].map(|axis| bands::band_count(&outline.curves, axis));
        let transforms = [0, 1].map(|axis| bands::transform(min[axis], max[axis], counts[axis]));
        let [[scale_x, offset_x], [scale_y, offset_y]] = transforms;

        self.blob.clear();
        self.blob.push(band_flags(counts));
        self.blob.push(em_per_unit.to_bits());
        self.blob
            .extend([min[0], min[1], max[0], max[1]].map(f32::to_bits));
        self.blob
            .extend([scale_x, scale_y, offset_x, offset_y].map(f32::to_bits));
        // The band headers, filled in with the lists.
        self.blob.resize(points_start(counts), 0);
        self.blob.extend_from_slice(&outline.point_words);

        let mut writer = ListWriter::new(&mut self.blob);
        for axis in HEADER_AXES {
            bands::fill_lists(
                &outline.curves,
                axis,
                em_per_unit,
                transforms[axis],
                counts[axis],
                &mut self.lists,
            )?;
            writer.write_axis(&self.lists[..counts[axis]], &outline.curves);
        }
        Ok(Some(&self.blob))
    }
}

/// Appends band lists to a blob and fills in the headers of their bands.
struct ListWriter<'a> {
    blob: &'a mut Vec<u32>,
    /// The word of the next band header.
    header: usize,
    /// The index of the next list entry.
    next_entry: usize,
}

impl<'a> ListWriter<'a> {
    /// Writes behind the point area, which is the end of `blob` so far.
    fn new(blob: &'a mut Vec<u32>) -> Self {
        Self {
            header: HEADER_WORDS,
            next_entry: 2 * blob.len(),
            blob,
        }
    }

    /// Writes the lists of all bands of one axis. A band with the same curves
    /// as the one before it shares its list.
    fn write_axis(&mut self, lists: &[Vec<u32>], curves: &[Curve]) {
        for (band, list) in lists.iter().enumerate() {
            self.blob[self.header] = if band > 0 && *list == lists[band - 1] {
                self.blob[self.header - 1]
            } else {
                self.write_list(list, curves)
            };
            self.header += 1;
        }
    }

    /// Appends a list and returns the header of its band.
    fn write_list(&mut self, list: &[u32], curves: &[Curve]) -> u32 {
        let header = BandList {
            count: list.len(),
            first: self.next_entry,
        }
        .header();
        for &index in list {
            let entry = curves[index as usize].first;
            if self.next_entry.is_multiple_of(2) {
                self.blob.push(entry);
            } else {
                *self.blob.last_mut().unwrap() |= entry << 16;
            }
            self.next_entry += 1;
        }
        header
    }
}
