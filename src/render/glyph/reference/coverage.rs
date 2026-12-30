//! How much of a pixel an outline covers: the Slug algorithm, a port of
//! `slugRender`.
//!
//! Two rays run through the sample, one along x and one along y. Each counts
//! the curves that it crosses, with the crossings near the sample weighted by
//! how much of the pixel lies beyond them. The results of both rays are
//! combined by how close their crossings are. `shaders/slug.wgsl` names the
//! source of the algorithm.

use crate::render::glyph::{
    color_math::saturate,
    format::{HEADER_WORDS, band_counts, list, points_start, unpack},
    validate::listed_curves,
};

/// The coverage of the pixel at `em` (em space, y up) whose size in em is
/// `ems_per_pixel`, as the shader computes it from the bands of the sample.
pub(crate) fn coverage(blob: &[u32], em: [f32; 2], ems_per_pixel: [f32; 2]) -> f32 {
    let pixels_per_em = ems_per_pixel.map(|size| 1.0 / size);
    rays_in_units(blob, em, pixels_per_em, true).cover(sample_lists(blob, em))
}

/// The coverage from every curve of the glyph, without bands and without
/// stopping early: what banding must not change.
pub(crate) fn coverage_unbanded(blob: &[u32], em: [f32; 2], ems_per_pixel: [f32; 2]) -> f32 {
    let pixels_per_em = ems_per_pixel.map(|size| 1.0 / size);
    let curves = listed_curves(blob);
    let all = curves.iter().copied();
    rays_in_units(blob, em, pixels_per_em, false).cover([all.clone(), all])
}

/// The lists of the horizontal and of the vertical band of the sample at
/// `em`.
pub(super) fn sample_lists(blob: &[u32], em: [f32; 2]) -> [impl Iterator<Item = u32> + '_; 2] {
    let band_max = band_counts(blob[0]).map(|count| count as i32 - 1);
    let float = |index: usize| f32::from_bits(blob[index]);
    let band = [0, 1].map(|axis| {
        let position = em[axis] * float(6 + axis) + float(8 + axis);
        (position as i32).clamp(0, band_max[axis]) as usize
    });
    let vertical_headers = HEADER_WORDS + band_max[1] as usize + 1;
    [
        list(blob, blob[HEADER_WORDS + band[1]]),
        list(blob, blob[vertical_headers + band[0]]),
    ]
}

/// The rays of the sample at `em`, which run in the units of the glyph.
///
/// The sample and the size of the pixel are converted once. That is exact, as
/// em per unit is a power of two, and the points need no conversion.
fn rays_in_units(
    blob: &[u32],
    em: [f32; 2],
    pixels_per_em: [f32; 2],
    early_exit: bool,
) -> Rays<'_, impl Fn(u32) -> [f32; 2]> {
    let em_per_unit = f32::from_bits(blob[1]);
    // The reciprocal of a power of two, from its exponent bits.
    let units_per_em = f32::from_bits(0x7F00_0000 - blob[1]);
    let sample = em.map(|value| value * units_per_em);
    Rays {
        points: &blob[points_start(band_counts(blob[0]))..],
        relative: move |word| {
            let [x, y] = unpack(word);
            [f32::from(x) - sample[0], f32::from(y) - sample[1]]
        },
        pixels_per_unit: pixels_per_em.map(|value| value * em_per_unit),
        flat: units_per_em * (1.0 / 65536.0),
        early_exit,
    }
}

/// The two rays of a sample.
pub(super) struct Rays<'a, F> {
    /// The point area of the blob.
    pub(super) points: &'a [u32],
    /// Turns a point word into a point relative to the sample.
    pub(super) relative: F,
    /// The size of such a relative distance in pixels, per axis.
    pub(super) pixels_per_unit: [f32; 2],
    /// Below this curvature a curve is taken as a line.
    pub(super) flat: f32,
    /// Whether a ray ends at the first curve that is wholly behind the pixel.
    /// The curves must then be sorted as in a band list.
    pub(super) early_exit: bool,
}

/// What one ray finds.
struct Crossings {
    /// The signed number of curves that it crosses.
    coverage: f32,
    /// How close the closest crossing is, from 0 (half a pixel or more) to 1.
    weight: f32,
}

impl<F: Fn(u32) -> [f32; 2]> Rays<'_, F> {
    /// The coverage from the horizontal ray over `curves[0]` and the vertical
    /// ray over `curves[1]`, with nonzero fill.
    pub(super) fn cover(&self, curves: [impl Iterator<Item = u32>; 2]) -> f32 {
        let [horizontal, vertical] = curves;
        let x = self.ray(horizontal, 0);
        let y = self.ray(vertical, 1);
        let weighted = (x.coverage * x.weight + y.coverage * y.weight).abs()
            / (x.weight + y.weight).max(1.0 / 65536.0);
        saturate(weighted.max(x.coverage.abs().min(y.coverage.abs())))
    }

    /// Follows the ray along the axis `along` over `curves`.
    ///
    /// The horizontal ray (0) finds where curves cross the y of the sample and
    /// measures in x. The vertical ray (1) works the other way round, with
    /// opposite signs.
    fn ray(&self, curves: impl Iterator<Item = u32>, along: usize) -> Crossings {
        let across = 1 - along;
        let sign = if along == 0 { 1.0 } else { -1.0 };
        let pixels_per_unit = self.pixels_per_unit[along];
        let mut coverage = 0.0f32;
        let mut weight = 0.0f32;
        for curve in curves {
            let [p1, p2, p3] =
                [0, 1, 2].map(|index| (self.relative)(self.points[curve as usize + index]));
            let furthest = p1[along].max(p2[along]).max(p3[along]);
            if self.early_exit && furthest * pixels_per_unit < -0.5 {
                break;
            }
            let code = root_code(p1[across], p2[across], p3[across]);
            if code != 0 {
                let roots = solve(p1, p2, p3, along, self.flat).map(|root| root * pixels_per_unit);
                if code & 1 != 0 {
                    coverage += sign * saturate(roots[0] + 0.5);
                    weight = weight.max(saturate(1.0 - roots[0].abs() * 2.0));
                }
                if code > 1 {
                    coverage -= sign * saturate(roots[1] + 0.5);
                    weight = weight.max(saturate(1.0 - roots[1].abs() * 2.0));
                }
            }
        }
        Crossings { coverage, weight }
    }
}

/// Which roots of a curve count, from the signs of its three coordinates
/// across the ray, relative to the sample: bit 0 for the first root, bit 8 for
/// the second. `-0.0` counts as negative.
fn root_code(y1: f32, y2: f32, y3: f32) -> u32 {
    let i1 = y1.to_bits() >> 31;
    let i2 = y2.to_bits() >> 30;
    let i3 = y3.to_bits() >> 29;
    let shift = (i2 & 2) | (i1 & !2);
    let shift = (i3 & 4) | (shift & !4);
    (0x2E74 >> shift) & 0x0101
}

/// The coordinates along the ray where a curve, relative to the sample,
/// crosses the ray.
///
/// They are at the roots of `a t² − 2b t + c` across the ray, with the
/// discriminant clamped at zero. Where `|a|` is below `flat`, the curve is
/// taken as a line.
fn solve(p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], along: usize, flat: f32) -> [f32; 2] {
    let across = 1 - along;
    let a = [0, 1].map(|axis| p1[axis] - p2[axis] * 2.0 + p3[axis]);
    let b = [0, 1].map(|axis| p1[axis] - p2[axis]);
    let ra = 1.0 / a[across];
    let rb = 0.5 / b[across];
    let d = (b[across] * b[across] - a[across] * p1[across])
        .max(0.0)
        .sqrt();
    let mut t1 = (b[across] - d) * ra;
    let mut t2 = (b[across] + d) * ra;
    if a[across].abs() < flat {
        t1 = p1[across] * rb;
        t2 = t1;
    }
    [t1, t2].map(|t| (a[along] * t - b[along] * 2.0) * t + p1[along])
}
