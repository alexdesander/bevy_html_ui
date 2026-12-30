//! Coverage of outlines.

use kurbo::{BezPath, ParamCurveNearest, Point, Shape};
use skrifa::outline::OutlinePen;

use crate::render::glyph::{
    GlyphData, OutlineBuilder, SYNTHETIC_BOLD, bounds,
    format::{
        BAND_COUNT_MASK, HEADER_WORDS, MAX_CURVES, MAX_CURVES_PER_BAND, band_counts, points_start,
        unpack,
    },
    outline::polygons,
    prepare_outline,
    reference::{
        coverage,
        coverage::{Rays, sample_lists},
        coverage_unbanded,
    },
    tests::{
        PreparedGlyph, assert_banded_is_unbanded, blob_curves, glyph_ids, original_outline,
        polygon_blob, prepared_glyphs, test_fonts,
    },
};

/// A blob's bounding box in em: min and max.
fn min_max(blob: &[u32]) -> ([f32; 2], [f32; 2]) {
    let [min_x, min_y, max_x, max_y] = bounds(blob);
    ([min_x, min_y], [max_x, max_y])
}

/// Whether some segment of `path` comes within `radius` of `point`.
fn near_outline(path: &BezPath, point: Point, radius: f64) -> bool {
    path.segments().any(|segment| {
        let reach = segment.bounding_box().inflate(radius, radius);
        reach.contains(point) && segment.nearest(point, 1e-9).distance_sq < radius * radius
    })
}

/// The coverages of an image of `width` × `height` pixels, sampled at their
/// centers, the top row first.
///
/// `origin` is the em position of the bottom-left corner of the image.
fn rasterize(
    blob: &[u32],
    pixels_per_em: f32,
    width: u32,
    height: u32,
    origin: [f32; 2],
) -> Vec<f32> {
    let ems_per_pixel = 1.0 / pixels_per_em;
    let mut image = Vec::with_capacity(width as usize * height as usize);
    for row in 0..height {
        let y = origin[1] + (height - row) as f32 * ems_per_pixel - 0.5 * ems_per_pixel;
        for column in 0..width {
            let x = origin[0] + column as f32 * ems_per_pixel + 0.5 * ems_per_pixel;
            image.push(coverage(blob, [x, y], [ems_per_pixel; 2]));
        }
    }
    image
}

/// [`coverage`] with rays that run in em: every point is converted, and the
/// sample and the size of the pixel stay as they are.
fn coverage_in_em(blob: &[u32], em: [f32; 2], ems_per_pixel: [f32; 2]) -> f32 {
    let pixels_per_em = [1.0 / ems_per_pixel[0], 1.0 / ems_per_pixel[1]];
    let em_per_unit = f32::from_bits(blob[1]);
    let points = &blob[points_start(band_counts(blob[0]))..];
    let rays = Rays {
        points,
        relative: |word: u32| {
            let [x, y] = unpack(word);
            [
                f32::from(x) * em_per_unit - em[0],
                f32::from(y) * em_per_unit - em[1],
            ]
        },
        pixels_per_unit: pixels_per_em,
        flat: 1.0 / 65536.0,
        early_exit: true,
    };
    rays.cover(sample_lists(blob, em))
}

#[test]
fn banded_coverage_equals_unbanded_coverage_on_every_test_glyph() {
    let mut data = GlyphData::new();
    let glyphs = prepared_glyphs(&mut data);
    for glyph in &glyphs {
        let case = format!("{} {} {:?}", glyph.name, glyph.glyph, glyph.coords);
        assert_banded_is_unbanded(
            data.blob(glyph.offset),
            &case,
            &[8.0, 16.0, 48.0, 200.0],
            40,
        );
    }
}

#[test]
fn the_last_curves_of_a_full_point_area_are_found() {
    // 16,000 loops of one curve each take three point words apiece, so the
    // lists name the 96 squares after them by entries far above 2^15; with
    // the squares' 384 lines the glyph has the most curves allowed.
    let mut builder = OutlineBuilder::new();
    for index in 0..16_000 {
        let [x, y] = [index % 125, index / 125].map(|cell| cell as f32 / 128.0);
        builder.move_to(x, y);
        builder.quad_to(x + 1.0 / 512.0, y + 1.0 / 512.0, x, y);
    }
    let side = 1.0 / 256.0;
    let squares: Vec<[[f32; 2]; 4]> = (0..96)
        .map(|index| {
            let [x, y] = [index as f32 / 96.0, 1.1];
            [[x, y], [x + side, y], [x + side, y + side], [x, y + side]]
        })
        .collect();
    let corners: Vec<&[[f32; 2]]> = squares.iter().map(|square| &square[..]).collect();
    polygons(&mut builder, &corners);
    let mut data = GlyphData::new();
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let blob = data.blob(offset);
    let curves = blob_curves(blob);
    assert_eq!(curves.len(), MAX_CURVES);
    let last = curves.iter().map(|&(entry, _)| entry).max().unwrap();
    assert!(last > 48_000, "{last}");

    let pixel = [1.0 / 4096.0; 2];
    for (index, &[[x, y], ..]) in squares.iter().enumerate() {
        let middle = side / 2.0;
        let center = [x + middle, y + middle];
        assert_eq!(coverage(blob, center, pixel), 1.0, "square {index}");
        // Unbanded coverage reads every curve: compare it on every eighth.
        if index % 8 != 7 {
            continue;
        }
        for sample in [
            [x, y + middle],
            [x + side, y + middle],
            [x + middle, y + side],
        ] {
            let (banded, unbanded) = (
                coverage(blob, sample, pixel),
                coverage_unbanded(blob, sample, pixel),
            );
            assert!(
                (banded - unbanded).abs() <= 1e-4,
                "square {index} at {sample:?}"
            );
            assert!(banded > 0.25, "square {index} at {sample:?}: {banded}");
        }
    }
}

#[test]
fn a_band_at_the_curve_limit_finds_every_curve() {
    // Thin rectangles side by side, whose sides fill every horizontal band
    // to the limit.
    let mut data = GlyphData::new();
    let rectangles: Vec<[[f32; 2]; 4]> = (0..MAX_CURVES_PER_BAND / 2)
        .map(|column| {
            let x = column as f32 / 256.0;
            [[x, 0.0], [x + 0.002, 0.0], [x + 0.002, 1.0], [x, 1.0]]
        })
        .collect();
    let corners: Vec<&[[f32; 2]]> = rectangles.iter().map(|corners| &corners[..]).collect();
    let offset = polygon_blob(&mut data, &corners);
    let blob = data.blob(offset);
    let header = blob[HEADER_WORDS];
    assert_eq!((header & BAND_COUNT_MASK) as usize, MAX_CURVES_PER_BAND);
    let pixel = [1.0 / 4096.0; 2];
    // Every seventh column, the first and the last among them.
    for (index, &[[x, _], ..]) in rectangles.iter().enumerate().step_by(7) {
        for (sample, expected) in [([x + 0.001, 0.5], 1.0), ([x + 0.003, 0.5], 0.0)] {
            assert_eq!(coverage(blob, sample, pixel), expected, "column {index}");
            assert_eq!(coverage_unbanded(blob, sample, pixel), expected);
        }
    }
}

#[test]
fn coverage_in_units_equals_coverage_in_em_bit_for_bit_on_every_test_glyph() {
    let mut data = GlyphData::new();
    let mut offsets = vec![data.unit_square(), data.tofu()];
    offsets.extend(prepared_glyphs(&mut data).iter().map(|glyph| glyph.offset));
    let mut builder = OutlineBuilder::new();
    let fonts = test_fonts();
    let (_, font, _) = &fonts[0];
    for glyph in glyph_ids(font) {
        let bold = prepare_outline(
            font,
            glyph,
            &[],
            None,
            SYNTHETIC_BOLD,
            &mut builder,
            &mut data,
        );
        offsets.extend(bold.unwrap().map(|outline| outline.offset));
    }
    let mut samples = 0;
    for offset in offsets {
        let blob = data.blob(offset);
        let (min, max) = min_max(blob);
        for pixels_per_em in [3.0, 8.0, 16.7, 48.0, 200.0, 4096.0] {
            let pixel = [1.0 / pixels_per_em, 1.3 / pixels_per_em];
            for row in 0..=40 {
                for column in 0..=40 {
                    // Steps that do not line up with the unit grid.
                    let x = min[0] - 2.0 * pixel[0]
                        + (max[0] - min[0] + 4.0 * pixel[0]) * column as f32 / 40.37;
                    let y = min[1] - 2.0 * pixel[1]
                        + (max[1] - min[1] + 4.0 * pixel[1]) * row as f32 / 40.29;
                    let units = coverage(blob, [x, y], pixel);
                    let em = coverage_in_em(blob, [x, y], pixel);
                    assert_eq!(
                        units.to_bits(),
                        em.to_bits(),
                        "blob {offset} at {pixels_per_em} ppem, ({x}, {y}): {units}, {em}"
                    );
                    samples += 1;
                }
            }
        }
    }
    assert!(samples > 400_000, "{samples}");
}

#[test]
fn coverage_is_zero_or_one_where_the_winding_is_constant_nearby() {
    let mut data = GlyphData::new();
    let mut checked = 0;
    for prepared in prepared_glyphs(&mut data) {
        let PreparedGlyph { name, glyph, .. } = prepared;
        let blob = data.blob(prepared.offset);
        let path = original_outline(&prepared.font, glyph, &prepared.coords);
        let (min, max) = min_max(blob);
        for pixels_per_em in [16.0, 48.0] {
            let pixel = 1.0 / pixels_per_em;
            for row in 0..=24 {
                for column in 0..=24 {
                    let x = min[0] - pixel + (max[0] - min[0] + 2.0 * pixel) * column as f32 / 24.0;
                    let y = min[1] - pixel + (max[1] - min[1] + 2.0 * pixel) * row as f32 / 24.0;
                    let point = Point::new(f64::from(x), f64::from(y));
                    // Constant winding over the ±1 pixel square, with room
                    // for the conversion to quantized quadratics.
                    if near_outline(&path, point, 1.5 * f64::from(pixel)) {
                        continue;
                    }
                    let expected = if path.winding(point) != 0 { 1.0 } else { 0.0 };
                    let actual = coverage(blob, [x, y], [pixel; 2]);
                    assert!(
                        (actual - expected).abs() <= 1e-3,
                        "{name} {glyph} at {pixels_per_em} ppem, ({x}, {y}): {actual}, \
                         expected {expected}"
                    );
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 10_000);
}

#[test]
fn rasterize_matches_a_supersampled_winding_raster() {
    let mut data = GlyphData::new();
    let pixels_per_em = 24.0;
    let pixel = 1.0 / pixels_per_em;
    let mut largest = 0.0f32;
    let (mut total, mut pixels) = (0.0, 0);
    for glyph in prepared_glyphs(&mut data) {
        let blob = data.blob(glyph.offset);
        let path = original_outline(&glyph.font, glyph.glyph, &glyph.coords);
        let (min, max) = min_max(blob);
        let origin = min.map(|value| (value * pixels_per_em).floor() * pixel - pixel);
        let [width, height] =
            [0, 1].map(|axis| ((max[axis] - origin[axis]) * pixels_per_em).ceil() as u32 + 1);
        let image = rasterize(blob, pixels_per_em, width, height, origin);
        for row in 0..height {
            for column in 0..width {
                let mut inside = 0;
                for sub_row in 0..8 {
                    for sub_column in 0..8 {
                        let x =
                            origin[0] + (column as f32 + (sub_column as f32 + 0.5) / 8.0) * pixel;
                        let y = origin[1]
                            + (height as f32 - row as f32 - (sub_row as f32 + 0.5) / 8.0) * pixel;
                        if path.winding(Point::new(f64::from(x), f64::from(y))) != 0 {
                            inside += 1;
                        }
                    }
                }
                let expected = inside as f32 / 64.0;
                let actual = image[(row * width + column) as usize];
                if expected == 0.0 && actual == 0.0 {
                    continue;
                }
                let error = (actual - expected).abs();
                largest = largest.max(error);
                total += f64::from(error);
                pixels += 1;
            }
        }
    }
    // Measured over every test glyph at 24 pixels per em, on the 3,626
    // pixels either raster covers: largest error 0.283, mean 0.0256. The
    // rays sample a pixel differently from a box filter, most of all at
    // corners.
    let mean = total / f64::from(pixels);
    assert!(largest <= 0.35, "largest error {largest}");
    assert!(mean <= 0.035, "mean error {mean}");
}

#[test]
fn the_unit_square_is_covered_inside_and_half_covered_on_its_edges() {
    let data = GlyphData::new();
    let square = data.blob(data.unit_square());
    let pixel = [1.0 / 16.0; 2];
    assert_eq!(coverage(square, [0.5, 0.5], pixel), 1.0);
    for outside in [[1.5, 0.5], [-0.5, 0.5], [0.5, 1.5], [0.5, -0.5], [3.0, 3.0]] {
        assert_eq!(coverage(square, outside, pixel), 0.0);
    }
    // Pixels centered on each edge; the rays pass exactly through corners.
    for edge in [[0.0, 0.5], [1.0, 0.5], [0.5, 0.0], [0.5, 1.0]] {
        assert_eq!(coverage(square, edge, pixel), 0.5);
    }
}

#[test]
fn overlapping_contours_fill_by_the_nonzero_rule_in_either_direction() {
    let mut data = GlyphData::new();
    let counter_clockwise = |x: f32| [[x, 0.0], [x + 1.0, 0.0], [x + 1.0, 1.0], [x, 1.0]];
    let clockwise = |x: f32| [[x, 0.0], [x, 1.0], [x + 1.0, 1.0], [x + 1.0, 0.0]];
    let pixel = [1.0 / 64.0; 2];
    for square in [counter_clockwise, clockwise] {
        let offset = polygon_blob(&mut data, &[&square(0.0), &square(0.5)]);
        let blob = data.blob(offset);
        // One square, both squares, then outside.
        for (x, expected) in [(0.25, 1.0), (0.75, 1.0), (1.25, 1.0), (1.75, 0.0)] {
            assert_eq!(coverage(blob, [x, 0.5], pixel), expected, "at x = {x}");
            assert_eq!(coverage_unbanded(blob, [x, 0.5], pixel), expected);
        }
    }
}

#[test]
fn rays_through_vertices_count_each_crossing_once() {
    let mut data = GlyphData::new();
    let diamond = polygon_blob(
        &mut data,
        &[&[[0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 0.5]]],
    );
    // A dart, whose concave vertex at (0.5, 0.5) the rays touch.
    let dart = polygon_blob(
        &mut data,
        &[&[[0.0, 0.0], [1.0, 0.5], [0.0, 1.0], [0.5, 0.5]]],
    );
    let pixel = [1.0 / 64.0; 2];
    for (offset, sample, expected) in [
        (diamond, [0.5, 0.5], 1.0),
        (diamond, [1.5, 0.5], 0.0),
        (diamond, [-0.5, 0.5], 0.0),
        (diamond, [0.5, 1.5], 0.0),
        (diamond, [0.5, -0.5], 0.0),
        (dart, [0.75, 0.5], 1.0),
        (dart, [0.25, 0.5], 0.0),
        (dart, [-0.5, 0.5], 0.0),
        (dart, [1.5, 0.5], 0.0),
    ] {
        let blob = data.blob(offset);
        assert_eq!(coverage(blob, sample, pixel), expected, "at {sample:?}");
        assert_eq!(
            coverage_unbanded(blob, sample, pixel),
            expected,
            "at {sample:?}"
        );
    }
}

#[test]
fn rays_tangent_to_a_curve_count_nothing() {
    let mut data = GlyphData::new();
    let mut builder = OutlineBuilder::new();
    // A rounded shape whose quadratics are horizontal at y = 0 and 1 and
    // vertical at x = 0 and 1.
    builder.move_to(1.0, 0.5);
    builder.quad_to(1.0, 1.0, 0.5, 1.0);
    builder.quad_to(0.0, 1.0, 0.0, 0.5);
    builder.quad_to(0.0, 0.0, 0.5, 0.0);
    builder.quad_to(1.0, 0.0, 1.0, 0.5);
    let offset = builder.finish(&mut data).unwrap().unwrap();
    let blob = data.blob(offset);
    let pixel = [1.0 / 64.0; 2];
    for (sample, expected) in [
        ([0.5, 0.5], 1.0),
        ([2.0, 1.0], 0.0),
        ([-1.0, 1.0], 0.0),
        ([2.0, 0.0], 0.0),
        ([1.0, 2.0], 0.0),
        ([0.0, -1.0], 0.0),
    ] {
        assert_eq!(coverage(blob, sample, pixel), expected, "at {sample:?}");
        assert_eq!(
            coverage_unbanded(blob, sample, pixel),
            expected,
            "at {sample:?}"
        );
    }
}

#[test]
fn samples_on_band_boundaries_find_their_curves() {
    let mut data = GlyphData::new();
    let squares: Vec<[[f32; 2]; 4]> = (0..8)
        .map(|index| {
            let low = index as f32 * 0.125;
            [[0.0, low], [1.0, low], [1.0, low + 0.1], [0.0, low + 0.1]]
        })
        .collect();
    let corners: Vec<&[[f32; 2]]> = squares.iter().map(|square| &square[..]).collect();
    let offset = polygon_blob(&mut data, &corners);
    let blob = data.blob(offset);
    let horizontal_count = band_counts(blob[0])[1];
    assert!(horizontal_count > 1);
    let [scale, offset] = [f32::from_bits(blob[7]), f32::from_bits(blob[9])];
    let pixel = 1.0 / 256.0;
    for boundary in 0..=horizontal_count {
        let y = (boundary as f32 - offset) / scale;
        for x in [0.5, 1.0, 0.0] {
            let banded = coverage(blob, [x, y], [pixel; 2]);
            assert_eq!(
                banded,
                coverage_unbanded(blob, [x, y], [pixel; 2]),
                "at ({x}, {y})"
            );
            // Well inside or well between the squares, the answer is known.
            let inside = squares
                .iter()
                .any(|square| y > square[0][1] + 2.0 * pixel && y < square[2][1] - 2.0 * pixel);
            let between = squares
                .iter()
                .all(|square| y < square[0][1] - 2.0 * pixel || y > square[2][1] + 2.0 * pixel);
            if x == 0.5 && (inside || between) {
                assert_eq!(banded, if inside { 1.0 } else { 0.0 }, "at ({x}, {y})");
            }
        }
    }
}

#[test]
fn coverage_stays_finite_and_in_range_for_extreme_samples() {
    let data = GlyphData::new();
    let tofu = data.blob(data.tofu());
    for value in [f32::MAX, -f32::MAX, 1e30, -1e-30, 0.0, -0.0] {
        for pixel in [f32::MIN_POSITIVE, 1e-20, 1.0, 1e20, f32::MAX] {
            for em in [[value, 0.35], [0.12, value], [value, value]] {
                let banded = coverage(tofu, em, [pixel; 2]);
                let unbanded = coverage_unbanded(tofu, em, [pixel; 2]);
                assert!((0.0..=1.0).contains(&banded), "{banded} at {em:?}, {pixel}");
                assert!(
                    (0.0..=1.0).contains(&unbanded),
                    "{unbanded} at {em:?}, {pixel}"
                );
            }
        }
    }
}
