//! Rounded rectangles.

use super::geometry::{Corners, Sides, pixels};
use crate::{
    Rect,
    css::values::{CornerRadius, LengthPercentage},
    style::ComputedStyle,
};

/// A rectangle with rounded corners.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RoundedRect {
    /// The rectangle, in pixels.
    pub rect: Rect,
    /// Its corners.
    pub radii: Radii,
}

/// The radii of the corners of a rectangle in pixels, each the horizontal and
/// the vertical one.
///
/// They are already reduced so that the radii along each side fit it, as CSS
/// Backgrounds 3 section 5.5 says.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Radii {
    /// The top left corner.
    pub top_left: [f32; 2],
    /// The top right corner.
    pub top_right: [f32; 2],
    /// The bottom right corner.
    pub bottom_right: [f32; 2],
    /// The bottom left corner.
    pub bottom_left: [f32; 2],
}

impl Radii {
    /// The corners that `style` gives the box `rect`, which is in pixels at
    /// `scale`. Corners that are not `rounded` are square.
    pub(super) fn of_box(
        style: &ComputedStyle,
        rect: Rect,
        scale: f32,
        rounded: Corners<bool>,
    ) -> Radii {
        let length = |value: &LengthPercentage, basis: f32| pixels(value, basis, scale).max(0.0);
        let corner = |radius: &CornerRadius, rounded: bool| {
            let pair = [
                length(&radius.horizontal, rect.width),
                length(&radius.vertical, rect.height),
            ];
            if rounded { pair } else { [0.0; 2] }
        };
        let [top_left, top_right, bottom_right, bottom_left] = [
            (&style.border_top_left_radius, rounded[0]),
            (&style.border_top_right_radius, rounded[1]),
            (&style.border_bottom_right_radius, rounded[2]),
            (&style.border_bottom_left_radius, rounded[3]),
        ]
        .map(|(radius, rounded)| corner(radius, rounded));
        if [top_left, top_right, bottom_right, bottom_left] == [[0.0; 2]; 4] {
            return Radii::default();
        }
        // A corner with one radius of 0 is square, but its other radius still
        // counts when the corners are reduced to fit. Chromium does the same.
        Radii {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
        .fitted(rect)
    }

    /// Four round corners of the same radius.
    pub(super) fn uniform(radius: f32) -> Radii {
        Radii {
            top_left: [radius; 2],
            top_right: [radius; 2],
            bottom_right: [radius; 2],
            bottom_left: [radius; 2],
        }
    }

    /// Whether every corner is square.
    pub fn is_zero(&self) -> bool {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
        .iter()
        .all(|corner| corner[0] <= 0.0 || corner[1] <= 0.0)
    }

    /// The radii, all reduced by the same factor so that those along each side
    /// of `rect` fit it. A corner with a radius of 0 becomes square.
    pub(super) fn fitted(self, rect: Rect) -> Radii {
        let Radii {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        } = self;
        let factor = [
            (rect.width, top_left[0] + top_right[0]),
            (rect.width, bottom_left[0] + bottom_right[0]),
            (rect.height, top_left[1] + bottom_left[1]),
            (rect.height, top_right[1] + bottom_right[1]),
        ]
        .into_iter()
        .filter(|&(_, sum)| sum > 0.0)
        .map(|(side, sum)| side / sum)
        .fold(1.0_f32, f32::min);
        let reduce = |pair: [f32; 2]| {
            if pair[0] > 0.0 && pair[1] > 0.0 {
                pair.map(|radius| radius * factor)
            } else {
                [0.0; 2]
            }
        };
        Radii {
            top_left: reduce(top_left),
            top_right: reduce(top_right),
            bottom_right: reduce(bottom_right),
            bottom_left: reduce(bottom_left),
        }
    }

    /// The corners of the rectangle that lies `insets` inside this one: each
    /// radius less the insets of its sides. A corner becomes square once one
    /// of its radii is gone.
    pub(super) fn inset(self, [top, right, bottom, left]: Sides<f32>) -> Radii {
        let less = |[x, y]: [f32; 2], dx: f32, dy: f32| match [x - dx, y - dy] {
            radii if radii[0] > 0.0 && radii[1] > 0.0 => radii,
            _ => [0.0; 2],
        };
        Radii {
            top_left: less(self.top_left, left, top),
            top_right: less(self.top_right, right, top),
            bottom_right: less(self.bottom_right, right, bottom),
            bottom_left: less(self.bottom_left, left, bottom),
        }
    }
}
