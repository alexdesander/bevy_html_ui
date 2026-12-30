//! Gradients in pixels: turns a computed gradient and the size of the area it
//! fills into a line or an ellipse with colors along it.

use std::sync::Arc;

use super::{Gradient, GradientLine, GradientStop, Paint, bytes, geometry::pixels};
use crate::css::values::{
    self, Color, ColorStop, LengthPercentage, Position2, RadialExtent, RadialShape,
};

/// The farthest that an offset is from the start of the line, in lengths of
/// the line.
const MAX_OFFSET: f32 = 1e9;

/// The radius up to which a radial gradient is a single point, in pixels.
const MAX_POINT_RADIUS: f32 = 1e-4;

/// The paint of `gradient` over an area of `width` and `height` in pixels, both
/// more than 0. `current` is the value of `currentcolor`.
///
/// It is a plain color if all of the area has the same one. `None` if all of it
/// is transparent.
pub(super) fn resolve(
    gradient: &values::Gradient,
    (width, height): (f32, f32),
    current: Color,
    scale: f32,
) -> Option<Paint> {
    let (line, length) = match &gradient.line {
        values::GradientLine::Angle(degrees) => {
            let (sin, cos) = f64::from(*degrees).to_radians().sin_cos();
            linear_line((sin as f32, -cos as f32), width, height)
        }
        // The line goes across the middle of the other diagonal, so that both
        // corners beside its end get the same color.
        values::GradientLine::To(x, y) if *x != 0 && *y != 0 => {
            let direction = (f32::from(*x) * height, f32::from(*y) * width);
            let length = direction.0.hypot(direction.1);
            linear_line((direction.0 / length, direction.1 / length), width, height)
        }
        values::GradientLine::To(x, y) => {
            linear_line((f32::from(*x), f32::from(*y)), width, height)
        }
        values::GradientLine::Radial { shape, center } => {
            let center = center_point(center, width, height, scale);
            let radii = ending_radii(shape, center, width, height, scale);
            (GradientLine::Radial { center, radii }, radii[0])
        }
    };
    let stops = resolve_stops(&gradient.stops, length, current, scale);
    let last = stops.last()?.color;
    let is_point = matches!(
        line,
        GradientLine::Radial { radii: [x, y], .. }
            if x <= MAX_POINT_RADIUS || y <= MAX_POINT_RADIUS
    );
    if is_point || stops.iter().all(|stop| stop.color == last) {
        return (last[3] > 0).then_some(Paint::Color(last));
    }
    if stops.iter().all(|stop| stop.color[3] == 0) {
        return None;
    }
    Some(Paint::Gradient(Arc::new(Gradient { line, stops })))
}

/// The line through the middle of the area in the unit direction `direction`,
/// and its length. It is so long that lines at right angles to it through its
/// ends touch the corners.
fn linear_line(direction: (f32, f32), width: f32, height: f32) -> (GradientLine, f32) {
    let length = width * direction.0.abs() + height * direction.1.abs();
    let half = [direction.0 * length * 0.5, direction.1 * length * 0.5];
    let middle = [width * 0.5, height * 0.5];
    let line = GradientLine::Linear {
        start: [middle[0] - half[0], middle[1] - half[1]],
        end: [middle[0] + half[0], middle[1] + half[1]],
    };
    (line, length)
}

fn center_point(center: &Position2, width: f32, height: f32, scale: f32) -> [f32; 2] {
    [
        pixels(&center.x, width, scale),
        pixels(&center.y, height, scale),
    ]
}

/// The horizontal and vertical radius of the ending shape of a radial gradient
/// around the center `(x, y)`.
fn ending_radii(
    shape: &RadialShape,
    [x, y]: [f32; 2],
    width: f32,
    height: f32,
    scale: f32,
) -> [f32; 2] {
    let (circle, extent) = match shape {
        RadialShape::Circle(radius) => return [pixels(radius, 0.0, scale).max(0.0); 2],
        RadialShape::Ellipse(across, down) => {
            return [
                pixels(across, width, scale).max(0.0),
                pixels(down, height, scale).max(0.0),
            ];
        }
        RadialShape::Extent { circle, extent } => (*circle, *extent),
    };
    // How far the two sides across each axis are.
    let (sides_x, sides_y) = ([x.abs(), (x - width).abs()], [y.abs(), (y - height).abs()]);
    let nearest = |sides: [f32; 2]| sides[0].min(sides[1]);
    let farthest = |sides: [f32; 2]| sides[0].max(sides[1]);
    match extent {
        RadialExtent::ClosestSide if circle => [nearest(sides_x).min(nearest(sides_y)); 2],
        RadialExtent::FarthestSide if circle => [farthest(sides_x).max(farthest(sides_y)); 2],
        RadialExtent::ClosestSide => [nearest(sides_x), nearest(sides_y)],
        RadialExtent::FarthestSide => [farthest(sides_x), farthest(sides_y)],
        RadialExtent::ClosestCorner => {
            radii_through_corner([nearest(sides_x), nearest(sides_y)], circle)
        }
        RadialExtent::FarthestCorner => {
            radii_through_corner([farthest(sides_x), farthest(sides_y)], circle)
        }
    }
}

/// The radii of the shape through a corner that is `corner` away from the
/// center along x and y.
fn radii_through_corner(corner: [f32; 2], circle: bool) -> [f32; 2] {
    if circle {
        return [corner[0].hypot(corner[1]); 2];
    }
    if corner[0] <= 0.0 || corner[1] <= 0.0 {
        return [0.0; 2];
    }
    // The ellipse has the ratio of the one that touches the sides, which are
    // as far away as the corner is.
    corner.map(|side| side * std::f32::consts::SQRT_2)
}

/// The colors and their offsets along a line of `length` pixels. Hints are
/// replaced by colors as Chromium does.
fn resolve_stops(
    stops: &[ColorStop],
    length: f32,
    current: Color,
    scale: f32,
) -> Vec<GradientStop> {
    let offsets = resolve_offsets(stops, length, scale);
    let stop_at = |index: usize| GradientStop {
        offset: offsets[index],
        color: match stops.get(index) {
            Some(ColorStop::Color { color, .. }) => bytes(match color {
                Color::CurrentColor => current,
                color => *color,
            }),
            _ => [0; 4],
        },
    };
    let mut resolved = Vec::with_capacity(stops.len());
    for (index, stop) in stops.iter().enumerate() {
        match stop {
            ColorStop::Color { .. } => resolved.push(stop_at(index)),
            // The parser only accepts a hint between two colors.
            ColorStop::Hint(_) if index > 0 && index + 1 < stops.len() => push_hint(
                &mut resolved,
                stop_at(index - 1),
                offsets[index],
                stop_at(index + 1),
            ),
            ColorStop::Hint(_) => {}
        }
    }
    resolved
}

/// The offset of each stop and hint along a line of `length` pixels, fixed up
/// as CSS Images 3 section 3.4.3 says.
fn resolve_offsets(stops: &[ColorStop], length: f32, scale: f32) -> Vec<f32> {
    let offset_of = |position: &LengthPercentage| {
        let offset = match position {
            LengthPercentage::Percentage(fraction) => *fraction,
            position => pixels(position, length, scale) / length,
        };
        if offset.is_finite() {
            offset.clamp(-MAX_OFFSET, MAX_OFFSET)
        } else {
            0.0
        }
    };
    let mut offsets: Vec<Option<f32>> = stops
        .iter()
        .map(|stop| match stop {
            ColorStop::Color { position, .. } => position.as_ref().map(offset_of),
            ColorStop::Hint(position) => Some(offset_of(position)),
        })
        .collect();

    // Without a position, the first stop is at the start and the last one at
    // the end.
    let count = offsets.len();
    if let Some(first) = offsets.first_mut() {
        first.get_or_insert(0.0);
    }
    if count > 1
        && let Some(last) = offsets.last_mut()
    {
        last.get_or_insert(1.0);
    }
    // No stop comes before an earlier one.
    let mut largest = f32::NEG_INFINITY;
    for offset in offsets.iter_mut().flatten() {
        largest = largest.max(*offset);
        *offset = largest;
    }

    // The other stops without a position go evenly between their neighbors.
    let mut placed = Vec::with_capacity(count);
    while placed.len() < count {
        let index = placed.len();
        if let Some(offset) = offsets[index] {
            placed.push(offset);
            continue;
        }
        let run = offsets[index..]
            .iter()
            .take_while(|offset| offset.is_none())
            .count();
        let before = placed.last().copied().unwrap_or(0.0);
        let after = offsets
            .get(index + run)
            .copied()
            .flatten()
            .unwrap_or(before);
        for step in 1..=run {
            placed.push(before + (after - before) * step as f32 / (run + 1) as f32);
        }
    }
    placed
}

/// Adds the colors that stand for a hint at `offset` between `left` and
/// `right`.
///
/// As in Chromium there are nine of them, close together on the side where the
/// color changes fast.
fn push_hint(stops: &mut Vec<GradientStop>, left: GradientStop, offset: f32, right: GradientStop) {
    let (before, after) = (offset - left.offset, right.offset - offset);
    let total = right.offset - left.offset;
    if (before - after).abs() <= f32::EPSILON {
        // In the middle a hint changes nothing.
        return;
    }
    if before <= f32::EPSILON {
        let color = right.color;
        return stops.push(GradientStop { offset, color });
    }
    if after <= f32::EPSILON {
        let color = left.color;
        return stops.push(GradientStop { offset, color });
    }
    let exponent = 0.5_f32.ln() / (before / total).ln();
    let along = |start: f32, length: f32, part: f32| start + length * part;
    let offset_of = |step: usize| {
        if before > after {
            match step {
                0..7 => along(left.offset, before, (7 + step) as f32 / 13.0),
                _ => along(offset, after, (step - 6) as f32 / 3.0),
            }
        } else {
            match step {
                0..2 => along(left.offset, before, (step + 1) as f32 / 3.0),
                _ => along(offset, after, (step - 2) as f32 / 13.0),
            }
        }
    };
    for step in 0..9 {
        let offset = offset_of(step);
        let weight = ((offset - left.offset) / total).powf(exponent);
        stops.push(GradientStop {
            offset,
            color: mix(left.color, right.color, weight),
        });
    }
}

/// The color that is `weight` of the way from `a` to `b`, mixed with
/// premultiplied alpha.
fn mix(a: [u8; 4], b: [u8; 4], weight: f32) -> [u8; 4] {
    let between = |a: f32, b: f32| a + (b - a) * weight;
    let alpha = between(f32::from(a[3]), f32::from(b[3]));
    let mut mixed = [0; 4];
    for channel in 0..3 {
        let premultiplied = between(
            f32::from(a[channel]) * f32::from(a[3]),
            f32::from(b[channel]) * f32::from(b[3]),
        );
        if alpha > 0.0 {
            mixed[channel] = (premultiplied / alpha).round() as u8;
        }
    }
    mixed[3] = alpha.round() as u8;
    mixed
}
