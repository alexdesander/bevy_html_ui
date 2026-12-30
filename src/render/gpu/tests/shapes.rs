//! Shapes to compare the drawn pixels with, and the data of borders.

use super::Image;

/// Checks a drawing of a white shape. `shape` says which points are inside.
///
/// Pixels that are fully inside or outside have to be exact. Pixels at an edge
/// may be off by 8 of 255 from the area that is covered. `what` names the shape
/// in the message.
pub(super) fn assert_shape(image: &Image, what: &str, shape: impl Fn(f64, f64) -> bool) {
    const SAMPLES: u32 = 64;
    let mut wrong = Vec::new();
    for y in 0..image.height {
        for x in 0..image.width {
            let (x0, y0) = (f64::from(x), f64::from(y));
            let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
            let mut hits = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let offset = |sample: u32| (f64::from(sample) + 0.5) / f64::from(SAMPLES);
                    hits += u32::from(shape(x0 + offset(sx), y0 + offset(sy)));
                }
            }
            let whole =
                hits == SAMPLES * SAMPLES && corners.iter().all(|(dx, dy)| shape(x0 + dx, y0 + dy));
            let area = f64::from(hits) / f64::from(SAMPLES * SAMPLES);
            let [red, green, blue, alpha] = image.at(x, y);
            let good = if whole {
                alpha == 255
            } else if hits == 0 {
                alpha == 0
            } else {
                (f64::from(alpha) - area * 255.0).abs() <= 8.0
            };
            // The color is a premultiplied white.
            if !good || red != alpha || green != alpha || blue != alpha {
                wrong.push((x, y, image.at(x, y), area));
            }
        }
    }
    assert!(wrong.is_empty(), "{what}: {wrong:?}");
}

/// Whether a point is in a rectangle with round corners. `rect` is left, top,
/// right and bottom. `radii` has the horizontal and the vertical radius of each
/// corner, clockwise from the top left.
pub(super) fn in_rounded(x: f64, y: f64, rect: [f64; 4], radii: [(f64, f64); 4]) -> bool {
    let [left, top, right, bottom] = rect;
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    // The center of the ellipse of each corner, and the direction from there to
    // the corner.
    let corners = [
        (left + radii[0].0, top + radii[0].1, -1.0, -1.0),
        (right - radii[1].0, top + radii[1].1, 1.0, -1.0),
        (right - radii[2].0, bottom - radii[2].1, 1.0, 1.0),
        (left + radii[3].0, bottom - radii[3].1, -1.0, 1.0),
    ];
    corners
        .iter()
        .zip(radii)
        .all(|(&(cx, cy, sx, sy), (rx, ry))| {
            let (dx, dy) = ((x - cx) * sx, (y - cy) * sy);
            dx <= 0.0 || dy <= 0.0 || (dx / rx).powi(2) + (dy / ry).powi(2) <= 1.0
        })
}

/// How much of the pixel at `x` and `y` is covered, from 0 to 1. `inside` says
/// which points are.
pub(super) fn sampled(x: u32, y: u32, inside: &dyn Fn(f64, f64) -> bool) -> f64 {
    const SAMPLES: u32 = 16;
    let at = |pixel: u32, sample: u32| f64::from(pixel) + (f64::from(sample) + 0.5) / 16.0;
    let covered = (0..SAMPLES * SAMPLES)
        .filter(|sample| inside(at(x, sample % SAMPLES), at(y, sample / SAMPLES)))
        .count();
    covered as f64 / f64::from(SAMPLES * SAMPLES)
}

/// The words of a border of `widths` and `colors`.
pub(super) fn border_words(widths: [f32; 4], colors: [[f32; 4]; 4]) -> Vec<u32> {
    widths
        .iter()
        .chain(colors.as_flattened())
        .map(|number| number.to_bits())
        .collect()
}
