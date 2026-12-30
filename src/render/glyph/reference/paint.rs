//! The color of a gradient, a port of `slugPaint`.

use std::f32::consts::PI;

use crate::render::glyph::{
    color_math::saturate,
    format::{
        EXTEND_REFLECT, EXTEND_REPEAT, MAX_STOPS, PAINT_HEADER_WORDS, PAINT_MASK_WORD,
        PAINT_RADIAL, PAINT_STOP_WORDS, PAINT_SWEEP, PaintHeader,
    },
};

/// The color of a paint blob at `em`, in the em space of the outline that it
/// fills, y up. It is premultiplied linear RGBA.
///
/// `foreground` is the color of the text, also premultiplied linear RGBA. The
/// stops in the color mask take its color, and its alpha fades the whole
/// paint.
pub(crate) fn paint(blob: &[u32], em: [f32; 2], foreground: [f32; 4]) -> [f32; 4] {
    let header = PaintHeader::from_word(blob[0]);
    match position(blob, header.kind, em) {
        // Far out, or not a number, nothing is drawn.
        Some(t) if t.abs() <= 1e30 => {
            let color = Stops::new(blob, header.stops, foreground).color(extend(t, header.extend));
            color.map(|channel| saturate(channel * foreground[3]))
        }
        _ => [0.0; 4],
    }
}

/// Where `em` is in the gradient: 0 at its start and 1 at its end. `None`
/// where the gradient draws nothing.
fn position(blob: &[u32], kind: u32, em: [f32; 2]) -> Option<f32> {
    let float = |index: usize| f32::from_bits(blob[index]);
    let g = [
        float(1) * em[0] + float(2) * em[1] + float(3),
        float(4) * em[0] + float(5) * em[1] + float(6),
    ];
    match kind {
        PAINT_RADIAL => radial_position(g, [float(7), float(8)], float(9), float(10)),
        PAINT_SWEEP => Some((turns(g) - float(7)) * float(8)),
        _ => Some(g[0]),
    }
}

/// The largest `t` whose circle goes through `g` and has a radius of 0 or
/// more.
///
/// The circles go from radius `r0` around the origin at 0 to radius `r1`
/// around `c1` at 1. `t` solves `a t² − 2b t + c = 0`.
fn radial_position(g: [f32; 2], c1: [f32; 2], r0: f32, r1: f32) -> Option<f32> {
    let dr = r1 - r0;
    let a = c1[0] * c1[0] + c1[1] * c1[1] - dr * dr;
    let b = g[0] * c1[0] + g[1] * c1[1] + r0 * dr;
    let c = g[0] * g[0] + g[1] * g[1] - r0 * r0;
    let has_radius = |t: &f32| r0 + t * dr >= 0.0;
    if a.abs() <= 1e-6 * (c1[0] * c1[0] + c1[1] * c1[1]).max(dr * dr) {
        // Circles that touch from inside: one root.
        return (b != 0.0).then(|| c / (2.0 * b)).filter(has_radius);
    }
    let discriminant = b * b - a * c;
    if discriminant >= 0.0 {
        let root = discriminant.sqrt();
        let t1 = (b + root) / a;
        let t2 = (b - root) / a;
        [t1.max(t2), t1.min(t2)].into_iter().find(has_radius)
    } else {
        None
    }
}

/// The angle of `g` in turns, in `[0, 1)`, from the x axis toward the y axis.
fn turns(g: [f32; 2]) -> f32 {
    let angle = if g == [0.0; 2] {
        0.0
    } else {
        g[1].atan2(g[0]) * (0.5 / PI)
    };
    if angle < 0.0 { angle + 1.0 } else { angle }
}

/// Applies the extend mode to a position.
fn extend(t: f32, mode: u32) -> f32 {
    match mode {
        EXTEND_REPEAT => t - t.floor(),
        EXTEND_REFLECT => {
            let period = t - (t * 0.5).floor() * 2.0;
            if period > 1.0 { 2.0 - period } else { period }
        }
        _ => t,
    }
}

/// The stops of a paint blob.
struct Stops<'a> {
    blob: &'a [u32],
    count: usize,
    /// The color of the text, with straight alpha.
    text_color: [f32; 3],
}

impl<'a> Stops<'a> {
    fn new(blob: &'a [u32], count: usize, foreground: [f32; 4]) -> Self {
        let [red, green, blue, alpha] = foreground;
        Self {
            blob,
            count: count.min(MAX_STOPS),
            text_color: if alpha > 0.0 {
                [red, green, blue].map(|channel| saturate(channel / alpha))
            } else {
                [0.0; 3]
            },
        }
    }

    /// The offset and the premultiplied color of the stop at `index`.
    fn stop(&self, index: usize) -> (f32, [f32; 4]) {
        let word = PAINT_HEADER_WORDS + index * PAINT_STOP_WORDS;
        let float = |index: usize| f32::from_bits(self.blob[word + index]);
        let alpha = float(4);
        let [red, green, blue] = if self.blob[PAINT_MASK_WORD] >> index & 1 != 0 {
            self.text_color
        } else {
            [float(1), float(2), float(3)]
        };
        (float(0), [red * alpha, green * alpha, blue * alpha, alpha])
    }

    /// The premultiplied color at `t`.
    fn color(&self, t: f32) -> [f32; 4] {
        let (mut low, mut from) = self.stop(0);
        let mut color = from;
        // Offsets ascend, so no segment after one that starts beyond t
        // applies.
        for index in 1..self.count {
            if t < low {
                break;
            }
            let (high, to) = self.stop(index);
            let fraction = if high > low {
                saturate((t - low) / (high - low))
            } else {
                1.0
            };
            color = [0, 1, 2, 3]
                .map(|channel| from[channel] + (to[channel] - from[channel]) * fraction);
            (low, from) = (high, to);
        }
        color
    }
}
