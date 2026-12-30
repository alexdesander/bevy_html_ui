//! Gradients: the geometry of each kind, and the paint blob.
//!
//! The shader evaluates every gradient in a space of its own, in which its
//! kind is simple to compute: a linear one runs from x = 0 to x = 1, a radial
//! one starts at the origin, and a sweep turns around the origin.

use skrifa::{
    color::{ColorStop, Extend, Transform},
    raw::types::Point,
};

use super::flatten::{Palette, Solid};
use crate::render::glyph::format::{
    EXTEND_PAD, EXTEND_REFLECT, EXTEND_REPEAT, MAX_STOPS, PAINT_LINEAR, PAINT_MASK_WORD,
    PAINT_RADIAL, PAINT_SWEEP, PaintHeader,
};

/// The narrowest sweep, in turns, so that 1 / (end − start) stays finite.
const MIN_SWEEP: f32 = 1e-6;

/// The kind and the geometry of a gradient.
///
/// The constructors take what the brush holds, in font units, and the em per
/// unit as `scale`.
pub(super) struct Gradient {
    kind: u32,
    /// From the em space of the brush to gradient space.
    to_gradient: Transform,
    /// The parameters of the kind, as the paint blob holds them.
    parameters: [f32; 4],
}

impl Gradient {
    /// The gradient along the line from `p0` to `p1`.
    pub(super) fn linear(p0: Point<f32>, p1: Point<f32>, scale: f32) -> Self {
        let start = [p0.x * scale, p0.y * scale];
        let line = [(p1.x - p0.x) * scale, (p1.y - p0.y) * scale];
        let length_squared = line[0] * line[0] + line[1] * line[1];
        Self {
            kind: PAINT_LINEAR,
            // x runs along the line, and y across it, in the same units.
            to_gradient: Transform {
                xx: line[0] / length_squared,
                xy: line[1] / length_squared,
                dx: -(start[0] * line[0] + start[1] * line[1]) / length_squared,
                yx: -line[1] / length_squared,
                yy: line[0] / length_squared,
                dy: (start[0] * line[1] - start[1] * line[0]) / length_squared,
            },
            parameters: [0.0; 4],
        }
    }

    /// The gradient from the circle around `c0` with radius `r0` to that
    /// around `c1` with radius `r1`.
    pub(super) fn radial(c0: Point<f32>, r0: f32, c1: Point<f32>, r1: f32, scale: f32) -> Self {
        Self {
            kind: PAINT_RADIAL,
            to_gradient: Transform {
                dx: -c0.x * scale,
                dy: -c0.y * scale,
                ..Transform::IDENTITY
            },
            parameters: [
                (c1.x - c0.x) * scale,
                (c1.y - c0.y) * scale,
                r0 * scale,
                r1 * scale,
            ],
        }
    }

    /// The gradient that turns around `center` between two angles, in degrees
    /// clockwise from the x axis.
    pub(super) fn sweep(center: Point<f32>, start_angle: f32, end_angle: f32, scale: f32) -> Self {
        let (start, end) = (start_angle / 360.0, end_angle / 360.0);
        Self {
            kind: PAINT_SWEEP,
            // The angles are clockwise, so gradient space has y down.
            to_gradient: Transform {
                xx: 1.0,
                yx: 0.0,
                xy: 0.0,
                yy: -1.0,
                dx: -center.x * scale,
                dy: center.y * scale,
            },
            parameters: [start, 1.0 / (end - start).max(MIN_SWEEP), 0.0, 0.0],
        }
    }

    /// Writes the paint blob of this gradient to `blob`, which it replaces.
    ///
    /// `to_brush` maps the em space of the filled outline to that of the
    /// brush. Returns whether the gradient can be drawn: its numbers must be
    /// finite and the palette must have its colors. Stops beyond the limit are
    /// left out.
    pub(super) fn write(
        &self,
        to_brush: Transform,
        stops: &[ColorStop],
        extend: Extend,
        palette: Palette,
        blob: &mut Vec<u32>,
    ) -> bool {
        let affine = self.to_gradient * to_brush;
        let rows = [
            affine.xx, affine.xy, affine.dx, affine.yx, affine.yy, affine.dy,
        ];
        let numbers = rows.iter().chain(&self.parameters);
        if !numbers.clone().all(|value| value.is_finite()) {
            return false;
        }
        let stops = &stops[..stops.len().min(MAX_STOPS)];
        let header = PaintHeader {
            kind: self.kind,
            extend: match extend {
                Extend::Repeat => EXTEND_REPEAT,
                Extend::Reflect => EXTEND_REFLECT,
                _ => EXTEND_PAD,
            },
            stops: stops.len(),
        };
        blob.clear();
        blob.push(header.word());
        blob.extend(numbers.map(|value| value.to_bits()));
        blob.push(0);
        debug_assert_eq!(blob.len(), PAINT_MASK_WORD + 1);
        let mut previous = 0.0f32;
        for (index, stop) in stops.iter().enumerate() {
            let color = match palette.color(stop.palette_index, stop.alpha) {
                Some(Solid::Color(color)) => color,
                Some(Solid::Foreground(alpha)) => {
                    blob[PAINT_MASK_WORD] |= 1 << index;
                    [0.0, 0.0, 0.0, alpha]
                }
                None => return false,
            };
            // skrifa sorts and normalizes the offsets. This only
            // corrects rounding.
            let offset = if stop.offset.is_finite() {
                stop.offset.clamp(previous, 1.0)
            } else {
                previous
            };
            previous = offset;
            blob.push(offset.to_bits());
            blob.extend(color.map(f32::to_bits));
        }
        true
    }
}
