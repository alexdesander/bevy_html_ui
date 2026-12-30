//! A second, simpler check of outline blobs for tests.
//!
//! It sorts the list entries to find the curves and compares every band with
//! every curve. The tests check that it accepts the same blobs as the fast
//! check.

use super::{bitmap_length, invalid, is_bitmap, outline::Header};
use crate::render::glyph::{
    GlyphError,
    bands::Curve,
    format::{
        HEADER_AXES, HEADER_WORDS, MAX_BANDS, MAX_CURVES, band_counts, list, points_start, unpack,
    },
};

/// Checks a blob as [`validate`](super::validate) does, with the simpler
/// check for outlines.
pub(in crate::render::glyph) fn validate_oracle(blob: &[u32]) -> Result<(), GlyphError> {
    if is_bitmap(blob) {
        bitmap_length(blob)?;
    } else {
        outline_length(blob)?;
    }
    Ok(())
}

/// Validates an outline blob and returns its length in words.
fn outline_length(blob: &[u32]) -> Result<usize, GlyphError> {
    let header = Header::read(blob)?;
    let offsets = listed_curves(blob);
    if offsets.is_empty() {
        return invalid("the glyph has no curves");
    }
    if offsets.len() > MAX_CURVES {
        return invalid("the glyph has more curves than the limit");
    }
    if offsets[offsets.len() - 1] as usize >= header.area {
        return invalid("a list entry points outside the point area");
    }
    let points = &blob[header.points_start..];
    let end = contours_end(points, &offsets)?;
    header.check_bounds(&points[..end])?;
    check_lists(blob, &header, &offsets)?;
    Ok(header.blob_length())
}

/// Checks that the curves at `offsets` form closed contours without gaps, and
/// returns the number of point words that they use.
fn contours_end(points: &[u32], offsets: &[u32]) -> Result<usize, GlyphError> {
    let mut position = 0;
    let mut index = 0;
    while index < offsets.len() {
        if offsets[index] as usize != position {
            return invalid("the point area has words no curve uses");
        }
        while index + 1 < offsets.len() && offsets[index + 1] == offsets[index] + 2 {
            index += 1;
        }
        let last_point = offsets[index] as usize + 2;
        if points[position] != points[last_point] {
            return invalid("a contour is not closed");
        }
        position = last_point + 1;
        index += 1;
    }
    Ok(position)
}

/// Checks the list of every band against every curve.
fn check_lists(blob: &[u32], header: &Header, offsets: &[u32]) -> Result<(), GlyphError> {
    let points = &blob[header.points_start..];
    let curves: Vec<Curve> = offsets
        .iter()
        .map(|&offset| {
            let control_points = [0, 1, 2].map(|index| unpack(points[offset as usize + index]));
            Curve::new(offset, control_points)
        })
        .collect();
    let mut seen = vec![usize::MAX; curves.len()];
    let mut band_header = HEADER_WORDS;
    for axis in HEADER_AXES {
        let along_ray = 1 - axis;
        let ranges: Vec<(usize, usize)> = curves
            .iter()
            .map(|curve| header.band_range(curve, axis))
            .collect();
        for band in 0..header.counts[axis] {
            let mark = axis * MAX_BANDS + band;
            let mut previous = i16::MAX;
            for entry in list(blob, blob[band_header]) {
                let index = offsets.binary_search(&entry).unwrap();
                let curve = &curves[index];
                if curve.is_parallel(axis) {
                    return invalid("a band holds a line parallel to its ray");
                }
                if curve.max[along_ray] > previous {
                    return invalid("a band list is not sorted");
                }
                previous = curve.max[along_ray];
                let (first, last) = ranges[index];
                if band < first || band > last {
                    return invalid("a band holds a curve outside it");
                }
                if seen[index] == mark {
                    return invalid("a band holds a curve twice");
                }
                seen[index] = mark;
            }
            band_header += 1;
            for (index, curve) in curves.iter().enumerate() {
                let (first, last) = ranges[index];
                if !curve.is_parallel(axis) && (first..=last).contains(&band) && seen[index] != mark
                {
                    return invalid("a band is missing a curve");
                }
            }
        }
    }
    Ok(())
}

/// Every list entry of an outline blob whose band lists are inside of it, in
/// ascending order without repeats.
pub(in crate::render::glyph) fn listed_curves(blob: &[u32]) -> Vec<u32> {
    let points_start = points_start(band_counts(blob[0]));
    let mut offsets: Vec<u32> = blob[HEADER_WORDS..points_start]
        .iter()
        .flat_map(|&header| list(blob, header))
        .collect();
    offsets.sort_unstable();
    offsets.dedup();
    offsets
}
