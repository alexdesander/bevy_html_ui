//! The words of [`Encoded::data`](super::Encoded::data): what only some quads
//! and clips need, so that the other instances stay small.
//!
//! [`QuadInstance::data`] is the index of the first word of a quad. Its flags
//! tell which words follow. All are `f32` bits, except where the table says
//! integer.
//!
//! | Kind | Words |
//! | --- | --- |
//! | border | 4 widths, then the 4 colors of the sides, as RGBA |
//! | tiles | x, y, width and height of a tile, then the distance from one tile to the next along x and along y, 0 without repetition |
//! | tiles of a gradient | the words of tiles, 4 numbers for its line, then as integers the index of its first stop and the number of stops |
//! | tiles of a part of an image | the words of tiles, then x, y, width and height of the part, in pixels of the file |
//! | shadow | the rectangle that casts it, the box that cuts it as rectangle, x radii and y radii, then the standard deviation of the blur along x and along y |
//! | group | as integers the x and y of its picture in the texture of groups |
//! | link of a clip chain | a rectangle with its x radii and y radii, the 6 numbers of the transform from the document to its space, then as an integer the next link, as in [`ClipRecord::chain`](super::ClipRecord::chain) |
//!
//! The stops of a gradient follow its other words. A stop is its offset and
//! its color, as 4 bytes with straight alpha.
//!
//! The 4 numbers for the line of a gradient let the shader compute the offset
//! at a point of the tile:
//!
//! - linear: how much the offset grows per pixel along x and along y, the
//!   offset at the top left of the tile, and 0
//! - radial: the x and y of the center, and 1 divided by each radius

use super::{edges::Edges, records::Shape};
use crate::{
    Rect,
    paint::{Gradient, GradientLine, Tiling, Transform},
    render::encode::QuadInstance,
};

/// The word of a gradient, counted from the first of its tiles, that is the
/// index of its first stop.
pub(super) const GRADIENT_STOPS_WORD: usize = 10;

/// How many words a link of a clip chain has.
const LINK_WORDS: usize = 19;

/// Adds numbers, and returns the index of the first.
pub(super) fn push_numbers(data: &mut Vec<u32>, numbers: &[f32]) -> u32 {
    let start = data.len() as u32;
    data.extend(numbers.iter().map(|number| number.to_bits()));
    start
}

/// Adds the words of a border, and returns the index of the first.
pub(super) fn push_border(data: &mut Vec<u32>, widths: [f32; 4], colors: [[f32; 4]; 4]) -> u32 {
    let start = push_numbers(data, &widths);
    push_numbers(data, colors.as_flattened());
    start
}

/// Adds the words of tiles, and returns the index of the first.
pub(super) fn push_tiling(data: &mut Vec<u32>, tiling: &Tiling) -> u32 {
    let Rect {
        x,
        y,
        width,
        height,
    } = tiling.tile;
    let distance = |repeats: bool, length: f32, spacing: f32| {
        if repeats { length + spacing } else { 0.0 }
    };
    let across = distance(tiling.repeat.0, width, tiling.spacing.0);
    let down = distance(tiling.repeat.1, height, tiling.spacing.1);
    push_numbers(data, &[x, y, width, height, across, down])
}

/// Adds the words of a gradient, which have to follow those of its tiles.
/// Returns the flag of its kind.
pub(super) fn push_gradient(data: &mut Vec<u32>, gradient: &Gradient) -> u32 {
    let (line, flag) = match gradient.line {
        GradientLine::Linear { start, end } => {
            let (x, y) = (end[0] - start[0], end[1] - start[1]);
            let square = (x * x + y * y).max(f32::MIN_POSITIVE);
            let (x, y) = (x / square, y / square);
            let at_top_left = -(start[0] * x + start[1] * y);
            ([x, y, at_top_left, 0.0], QuadInstance::LINEAR)
        }
        GradientLine::Radial { center, radii } => (
            [center[0], center[1], 1.0 / radii[0], 1.0 / radii[1]],
            QuadInstance::RADIAL,
        ),
    };
    push_numbers(data, &line);
    let first_stop = data.len() as u32 + 2;
    data.extend([first_stop, gradient.stops.len() as u32]);
    for stop in &gradient.stops {
        data.extend([stop.offset.to_bits(), u32::from_le_bytes(stop.color)]);
    }
    flag
}

/// Adds the part of an image that a tile shows. It has to follow the words of
/// the tiles.
pub(super) fn push_slice(data: &mut Vec<u32>, part: Rect) {
    push_numbers(data, &[part.x, part.y, part.width, part.height]);
}

/// Adds the words of a shadow, and returns the index of the first.
///
/// `caster` is the shape that casts it, and `cut` the box that cuts it out or
/// holds it. `blur` is the blur radius along each axis.
pub(super) fn push_shadow(data: &mut Vec<u32>, caster: Edges, cut: Shape, blur: [f32; 2]) -> u32 {
    let numbers = [caster, cut.rect, cut.radii_x, cut.radii_y];
    let start = push_numbers(data, numbers.as_flattened());
    // The standard deviation is half of the radius (CSS Backgrounds 3).
    push_numbers(data, &blur.map(|blur| blur * 0.5));
    start
}

/// Adds the words of a group, which the plan of the passes fills in later.
/// Returns the index of the first.
pub(super) fn push_group(data: &mut Vec<u32>) -> u32 {
    let start = data.len() as u32;
    data.extend([0; 2]);
    start
}

/// Adds a link of a clip chain. `inverse` maps the document to the space of
/// `shape`, and `next` is the rest of the chain. Returns the longer chain.
pub(super) fn push_link(data: &mut Vec<u32>, shape: Shape, inverse: Transform, next: u32) -> u32 {
    let numbers = [shape.rect, shape.radii_x, shape.radii_y];
    let start = push_numbers(data, numbers.as_flattened());
    push_numbers(data, &inverse.0);
    data.push(next);
    debug_assert_eq!(data.len() - start as usize, LINK_WORDS);
    start + 1
}
