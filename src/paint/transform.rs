//! Affine maps, and how the `transform` property becomes one.

use super::geometry::{pixels, round};
use crate::{Rect, css::values::TransformFunction, style::ComputedStyle};

/// An affine map of the plane, as the numbers of CSS's
/// `matrix(a, b, c, d, e, f)`.
///
/// It maps the point `(x, y)` to `(a x + c y + e, b x + d y + f)`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Transform(pub [f32; 6]);

/// The largest number that a map and its inverse may have to paint anything.
/// Lengths multiplied by it stay finite.
const MAX_FACTOR: f32 = 1e12;

impl Transform {
    /// The map that changes nothing.
    pub const IDENTITY: Transform = Transform([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// The map of the `transform` of `style`, for a border box of `width` and
    /// `height` in pixels at `scale`.
    ///
    /// It is relative to the point that stays in place, see
    /// [`origin`](Self::origin) and [`around`](Self::around).
    pub(crate) fn of(style: &ComputedStyle, (width, height): (f32, f32), scale: f32) -> Self {
        let mut map = Transform::IDENTITY.0.map(f64::from);
        for function in style.rare.transform.iter() {
            let inner = match function {
                TransformFunction::Translate(x, y) => {
                    let x = pixels(x, width, scale);
                    let y = pixels(y, height, scale);
                    [1.0, 0.0, 0.0, 1.0, f64::from(x), f64::from(y)]
                }
                TransformFunction::Scale(x, y) => {
                    [f64::from(*x), 0.0, 0.0, f64::from(*y), 0.0, 0.0]
                }
                TransformFunction::Rotate(angle) => {
                    let (sin, cos) = sin_cos_degrees(f64::from(*angle));
                    [cos, sin, -sin, cos, 0.0, 0.0]
                }
                TransformFunction::Skew(x, y) => {
                    let tan = |angle: f32| f64::from(angle).to_radians().tan();
                    [1.0, tan(*y), tan(*x), 1.0, 0.0, 0.0]
                }
                TransformFunction::Matrix(matrix) => {
                    let [a, b, c, d, e, f] = matrix.map(f64::from);
                    let scale = f64::from(scale);
                    [a, b, c, d, e * scale, f * scale]
                }
            };
            map = multiply_matrices(map, inner);
        }
        Transform(map.map(to_finite))
    }

    /// The `transform-origin` of `style`: the point that its transform leaves
    /// in place, from the top left corner of a border box of `width` and
    /// `height` in pixels at `scale`.
    pub(crate) fn origin(
        style: &ComputedStyle,
        (width, height): (f32, f32),
        scale: f32,
    ) -> (f32, f32) {
        let origin = &style.rare.transform_origin;
        (
            pixels(&origin.x, width, scale),
            pixels(&origin.y, height, scale),
        )
    }

    /// The same map applied relative to the point `(x, y)`.
    pub(super) fn around(self, x: f32, y: f32) -> Transform {
        let [a, b, c, d, e, f] = self.0.map(f64::from);
        let (x, y) = (f64::from(x), f64::from(y));
        let map = [a, b, c, d, e + x - a * x - c * y, f + y - b * x - d * y];
        Transform(map.map(to_finite))
    }

    /// The map that applies `inner` first, then this one.
    pub(super) fn then_inner(self, inner: Transform) -> Transform {
        let product = multiply_matrices(self.0.map(f64::from), inner.0.map(f64::from));
        Transform(product.map(to_finite))
    }

    /// Whether it only moves things.
    pub fn is_translation(self) -> bool {
        self.0[..4] == Transform::IDENTITY.0[..4]
    }

    /// Whether it only moves things, and by whole pixels.
    pub(crate) fn keeps_pixels(self) -> bool {
        self.is_translation() && self.0[4].fract() == 0.0 && self.0[5].fract() == 0.0
    }

    /// Whether rectangles stay rectangles along the axes.
    pub(crate) fn keeps_axes(self) -> bool {
        let [a, b, c, d, ..] = self.0;
        (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0)
    }

    /// Whether shadows in this space are snapped to the pixels of the
    /// document: rectangles stay along the axes, but whole pixels of the space
    /// need not be whole pixels of the document.
    pub(super) fn snaps_shadows(self) -> bool {
        self.keeps_axes() && !self.keeps_pixels()
    }

    /// How long a pixel along x and a pixel along y become.
    pub(crate) fn scales(self) -> [f32; 2] {
        let [a, b, c, d, ..] = self.0;
        [a.hypot(b), c.hypot(d)]
    }

    /// The factors for a blur along x and along y that make it reach equally
    /// far along both in the document, as Chromium blurs. They are 1 if the
    /// axes do not stay at right angles.
    #[cfg(any(test, feature = "plugin"))]
    pub(crate) fn blur_factors(self) -> [f32; 2] {
        let [a, b, c, d, ..] = self.0;
        let [x, y] = self.scales();
        if x == y || (a * c + b * d).abs() > 1e-4 * x * y {
            return [1.0; 2];
        }
        let factors = [(y / x).sqrt(), (x / y).sqrt()];
        if factors.iter().all(|factor| factor.is_finite()) {
            factors
        } else {
            [1.0; 2]
        }
    }

    /// The inverse map. `None` if this map leaves no area, or if a number of
    /// either map is too large to paint with.
    pub(crate) fn inverse(self) -> Option<Transform> {
        let [a, b, c, d, e, f] = self.0.map(f64::from);
        let determinant = a * d - b * c;
        let (a, b, c, d) = (
            d / determinant,
            -b / determinant,
            -c / determinant,
            a / determinant,
        );
        let inverse = [a, b, c, d, -(a * e + c * f), -(b * e + d * f)].map(|value| value as f32);
        let fits = |map: &[f32; 6]| {
            map.iter()
                .all(|value| value.is_finite() && value.abs() <= MAX_FACTOR)
        };
        (fits(&self.0) && fits(&inverse)).then_some(Transform(inverse))
    }

    /// Where the point `(x, y)` goes.
    pub fn apply(self, (x, y): (f32, f32)) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    /// The smallest rectangle around where `rect` goes.
    pub(crate) fn bounds(self, rect: Rect) -> Rect {
        let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
        let [first, rest @ ..] = [
            (rect.x, rect.y),
            (right, rect.y),
            (rect.x, bottom),
            (right, bottom),
        ]
        .map(|corner| self.apply(corner));
        let (mut least, mut most) = (first, first);
        for (x, y) in rest {
            least = (least.0.min(x), least.1.min(y));
            most = (most.0.max(x), most.1.max(y));
        }
        Rect {
            x: least.0,
            y: least.1,
            width: most.0 - least.0,
            height: most.1 - least.1,
        }
    }
}

/// The top left corner of `rect` moved to whole pixels.
pub(super) struct SnappedOrigin {
    /// The corner in pixels.
    pub(super) corner: (f32, f32),
    /// How far it moved, in CSS px.
    pub(super) moved: (f32, f32),
}

impl SnappedOrigin {
    /// Moves the corner of `rect`, which is in CSS px, to the nearest whole
    /// pixels at `scale`.
    pub(super) fn of(rect: Rect, scale: f32) -> SnappedOrigin {
        let (x, y) = (round(rect.x * scale), round(rect.y * scale));
        let moved = |snapped: f32, at: f32| {
            let moved = (snapped - at * scale) / scale;
            if moved.is_finite() { moved } else { 0.0 }
        };
        SnappedOrigin {
            corner: (x, y),
            moved: (moved(x, rect.x), moved(y, rect.y)),
        }
    }
}

/// The matrix that applies `inner` first, then `outer`.
pub(crate) fn multiply_matrices(outer: [f64; 6], inner: [f64; 6]) -> [f64; 6] {
    let [a, b, c, d, e, f] = outer;
    let [inner_a, inner_b, inner_c, inner_d, inner_e, inner_f] = inner;
    [
        a * inner_a + c * inner_b,
        b * inner_a + d * inner_b,
        a * inner_c + c * inner_d,
        b * inner_c + d * inner_d,
        a * inner_e + c * inner_f + e,
        b * inner_e + d * inner_f + f,
    ]
}

/// The sine and the cosine of an angle in degrees, exact for right angles.
pub(crate) fn sin_cos_degrees(degrees: f64) -> (f64, f64) {
    match degrees.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        turned => turned.to_radians().sin_cos(),
    }
}

/// `value` as the nearest finite `f32`, and 0 for NaN.
fn to_finite(value: f64) -> f32 {
    if value.is_nan() {
        return 0.0;
    }
    value.clamp(f64::from(-f32::MAX), f64::from(f32::MAX)) as f32
}
