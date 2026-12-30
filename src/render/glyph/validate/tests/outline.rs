use std::ops::Range;

use skrifa::MetadataProvider;

use crate::render::glyph::{
    BITMAP, GlyphData, OutlineBuilder, SYNTHETIC_BOLD,
    format::{
        BAND_COUNT_MASK, BandList, COARSEST_EM_PER_UNIT, FINEST_EM_PER_UNIT, HEADER_WORDS,
        HORIZONTAL_BANDS_SHIFT, band_counts, entry, points_start,
    },
    prepare_outline,
    tests::{assert_invalid, blob_curves, glyph_ids, prepared_glyphs, test_fonts},
    validate::{validate, validate_oracle},
};

/// Sets the list entry at `index`.
fn set_entry(blob: &mut [u32], index: usize, value: u32) {
    let shift = index % 2 * 16;
    blob[index / 2] = blob[index / 2] & !(0xFFFF << shift) | value << shift;
}

/// The outline blob of a B, which the test corrupts.
struct LetterB {
    blob: Vec<u32>,
    /// The curves by list entry.
    curves: Vec<(u32, [[f32; 2]; 3])>,
    /// How many horizontal bands it has, whose headers come first.
    horizontal_count: usize,
    /// Where the band headers end and the point area starts.
    points_start: usize,
}

impl LetterB {
    fn new() -> Self {
        let mut data = GlyphData::new();
        let mut builder = OutlineBuilder::new();
        let (_, font, _) = &test_fonts()[0];
        let glyph = font.charmap().map('B').unwrap();
        let outline = prepare_outline(font, glyph, &[], None, 0.0, &mut builder, &mut data)
            .unwrap()
            .unwrap();
        let blob = data.blob(outline.offset).to_vec();
        validate(&blob).unwrap();
        let counts = band_counts(blob[0]);
        Self {
            curves: blob_curves(&blob),
            horizontal_count: counts[1],
            points_start: points_start(counts),
            blob,
        }
    }

    /// Asserts that the blob breaks `rule` once `corrupt` has changed it, and
    /// that the oracle refuses it too.
    #[track_caller]
    fn reject(&self, corrupt: &dyn Fn(&mut Vec<u32>), rule: &str) {
        let mut corrupted = self.blob.clone();
        corrupt(&mut corrupted);
        assert_invalid(validate(&corrupted), rule);
        assert!(
            validate_oracle(&corrupted).is_err(),
            "the oracle accepts {rule:?}"
        );
    }

    /// The indices of the list entries of a horizontal band.
    fn band(&self, index: usize) -> Range<usize> {
        let list = BandList::from_header(self.blob[HEADER_WORDS + index]);
        list.first..list.end()
    }

    /// The list entries at `indices`.
    fn entries(&self, indices: Range<usize>) -> Vec<u32> {
        indices.map(|index| entry(&self.blob, index)).collect()
    }

    /// The points of the curve that a list entry names.
    fn points(&self, entry: u32) -> [[f32; 2]; 3] {
        let (_, points) = self
            .curves
            .iter()
            .find(|(offset, _)| *offset == entry)
            .unwrap();
        *points
    }

    /// Whether all points of a curve have the same position on `axis`.
    fn is_flat(&self, entry: u32, axis: usize) -> bool {
        let points = self.points(entry);
        points.iter().all(|point| point[axis] == points[0][axis])
    }

    /// The first horizontal band whose curves end at different max x, so that
    /// their order matters.
    fn sorted_band(&self) -> usize {
        let max_x = |entry: u32| {
            let points = self.points(entry);
            points.iter().map(|point| point[0]).fold(f32::MIN, f32::max)
        };
        (0..self.horizontal_count)
            .find(|&index| {
                let list = self.entries(self.band(index));
                list.len() >= 2 && max_x(list[0]) > max_x(list[list.len() - 1])
            })
            .unwrap()
    }
}

#[test]
fn validate_rejects_each_kind_of_corruption() {
    let glyph = LetterB::new();
    reject_corrupt_headers(&glyph);
    reject_corrupt_lists(&glyph);
    reject_corrupt_points(&glyph);
    reject_curves_in_wrong_bands(&glyph);
}

fn reject_corrupt_headers(glyph: &LetterB) {
    glyph.reject(
        &|blob| blob[0] += 1 << HORIZONTAL_BANDS_SHIFT,
        "the band transform does not map the bounds onto the bands",
    );
    glyph.reject(
        &|blob| blob[0] |= 0xFF << HORIZONTAL_BANDS_SHIFT,
        "a band count is beyond the limit",
    );
    glyph.reject(&|blob| blob[1] += 1, "em per unit is not a power of two");
    glyph.reject(
        &|blob| blob[1] = (COARSEST_EM_PER_UNIT * 2.0).to_bits(),
        "em per unit is outside the quantization range",
    );
    glyph.reject(
        &|blob| blob[1] = (FINEST_EM_PER_UNIT * 0.5).to_bits(),
        "em per unit is outside the quantization range",
    );
    // Checked as a bitmap blob, whose page bits hold the band counts.
    glyph.reject(
        &|blob| blob[0] |= BITMAP,
        "the atlas page is beyond the limit",
    );
    glyph.reject(
        &|blob| blob.truncate(5),
        "the blob is shorter than its header",
    );
    glyph.reject(&|blob| blob[0] |= 1 << 24, "reserved flag bits are set");
    glyph.reject(
        &|blob| blob[2] = f32::NAN.to_bits(),
        "the bounds are not finite and ordered",
    );
    glyph.reject(
        &|blob| blob.swap(3, 5),
        "the bounds are not finite and ordered",
    );
    glyph.reject(
        &|blob| blob[6] = (-f32::from_bits(blob[6])).to_bits(),
        "the band transform is not finite and positive",
    );
    glyph.reject(
        &|blob| blob[9] = f32::INFINITY.to_bits(),
        "the band transform is not finite and positive",
    );
    glyph.reject(
        &|blob| blob.truncate(HEADER_WORDS + 1),
        "the blob is shorter than its band headers",
    );
}

fn reject_corrupt_lists(glyph: &LetterB) {
    let points_start = glyph.points_start;
    let band = glyph.sorted_band();
    let (header, list) = (HEADER_WORDS + band, glyph.band(band));
    glyph.reject(
        &|blob| blob[header] += 1 << 30,
        "a band list is out of range",
    );
    glyph.reject(
        &|blob| blob[header] = blob[header] & BAND_COUNT_MASK | (points_start as u32 * 2 - 1) << 12,
        "a band list is out of range",
    );
    glyph.reject(
        // The list starts inside the point area.
        &|blob| blob[header] = blob[header] & BAND_COUNT_MASK | (points_start as u32 * 2) << 12,
        "a list entry points outside the point area",
    );
    glyph.reject(
        &|blob| set_entry(blob, list.start, 0xFFFF),
        "a list entry points outside the point area",
    );
    glyph.reject(
        &|blob| {
            let (first, last) = (entry(blob, list.start), entry(blob, list.end - 1));
            set_entry(blob, list.start, last);
            set_entry(blob, list.end - 1, first);
        },
        "a band list is not sorted",
    );
    glyph.reject(
        &|blob| {
            // Drop a curve that vertical bands still hold, keeping the order.
            let dropped = list
                .clone()
                .find(|&index| !glyph.is_flat(entry(blob, index), 0))
                .unwrap();
            for index in dropped..list.end - 1 {
                let next = entry(blob, index + 1);
                set_entry(blob, index, next);
            }
            blob[header] -= 1;
        },
        "a band is missing a curve",
    );
    glyph.reject(
        &|blob| blob.truncate(blob.len() - 1),
        "a band list is out of range",
    );
    glyph.reject(
        &|blob| {
            for word in &mut blob[HEADER_WORDS..points_start] {
                *word &= !BAND_COUNT_MASK;
            }
        },
        "the glyph has no curves",
    );
    glyph.reject(
        &|blob| blob[header] = blob[header] & !BAND_COUNT_MASK | 1025,
        "a band holds more curves than the limit",
    );
}

fn reject_corrupt_points(glyph: &LetterB) {
    let (points_start, curves) = (glyph.points_start, &glyph.curves);
    glyph.reject(
        &|blob| {
            let next_contour = curves.windows(2).find(|pair| pair[1].0 != pair[0].0 + 2);
            let last_point = next_contour.map_or(curves[curves.len() - 1].0, |pair| pair[0].0);
            let last_point = points_start + last_point as usize + 2;
            assert_eq!(blob[points_start], blob[last_point]);
            blob[last_point] ^= 1;
        },
        "a contour is not closed",
    );
    glyph.reject(
        // A control point far right of the stored bounds.
        &|blob| {
            let control = points_start + curves[0].0 as usize + 1;
            blob[control] = blob[control] & 0xFFFF_0000 | 0x7FFF;
        },
        "the bounds are not those of the points",
    );
    glyph.reject(
        // A spare word in front of the first contour.
        &|blob| {
            for header in &mut blob[HEADER_WORDS..points_start] {
                *header += 2 << 12;
            }
            blob.insert(points_start, blob[points_start]);
            let lists = 2 * (points_start + 1 + curves.last().unwrap().0 as usize + 3);
            for index in lists..2 * blob.len() {
                let value = entry(blob, index);
                set_entry(blob, index, value + 1);
            }
        },
        "the point area has words no curve uses",
    );
}

/// Corrupts the first entries of horizontal bands so that every curve stays
/// listed somewhere, and only the rules of the bands break.
fn reject_curves_in_wrong_bands(glyph: &LetterB) {
    let bands: Vec<Range<usize>> = (0..glyph.horizontal_count)
        .map(|index| glyph.band(index))
        .collect();
    let start_of = |condition: &dyn Fn(&[u32]) -> bool| {
        bands
            .iter()
            .find(|band| condition(&glyph.entries((*band).clone())))
            .unwrap()
            .start
    };
    let first_elsewhere = start_of(&|list| !list.is_empty() && !glyph.is_flat(list[0], 0));
    let horizontal_line = glyph
        .curves
        .iter()
        .find(|(offset, _)| glyph.is_flat(*offset, 1))
        .unwrap()
        .0;
    glyph.reject(
        &|blob| set_entry(blob, first_elsewhere, horizontal_line),
        "a band holds a line parallel to its ray",
    );
    let first_list = bands
        .iter()
        .find(|band| band.start == first_elsewhere)
        .unwrap();
    let first_entries = glyph.entries(first_list.clone());
    let outsider = glyph
        .curves
        .iter()
        .find(|(offset, _)| !glyph.is_flat(*offset, 1) && !first_entries.contains(offset))
        .unwrap()
        .0;
    glyph.reject(
        &|blob| set_entry(blob, first_elsewhere, outsider),
        "a band holds a curve outside it",
    );
    let second_elsewhere = start_of(&|list| list.len() >= 2 && !glyph.is_flat(list[1], 0));
    glyph.reject(
        &|blob| {
            let value = entry(blob, second_elsewhere);
            set_entry(blob, second_elsewhere + 1, value);
        },
        "a band holds a curve twice",
    );
}

#[test]
fn validate_and_its_oracle_accept_every_blob_of_the_test_fonts() {
    let mut data = GlyphData::new();
    let mut offsets = vec![data.unit_square(), data.tofu()];
    offsets.extend(prepared_glyphs(&mut data).iter().map(|glyph| glyph.offset));
    let mut builder = OutlineBuilder::new();
    for (_, font, locations) in test_fonts() {
        for glyph in glyph_ids(&font) {
            let bold = prepare_outline(
                &font,
                glyph,
                &locations[0],
                None,
                SYNTHETIC_BOLD,
                &mut builder,
                &mut data,
            );
            offsets.extend(bold.unwrap().map(|outline| outline.offset));
        }
    }
    for offset in offsets {
        let blob = data.blob(offset);
        validate(blob).unwrap();
        validate_oracle(blob).unwrap();
    }
}
