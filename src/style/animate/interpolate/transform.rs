//! Interpolation of `transform`.

use std::sync::Arc;

use super::values::{finite, length, lerp, number, px, px_of};
use crate::{
    css::values::{LengthPercentage, TransformFunction},
    paint::{multiply_matrices, sin_cos_degrees},
};

/// A 2D matrix `[a, b, c, d, e, f]`, as `matrix()` takes it.
type Matrix = [f64; 6];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The list of transform functions between `a` and `b`.
///
/// Identity functions fill up the shorter list. The functions at the start
/// that have the same kind in both lists interpolate one by one. The rest of
/// each list becomes one matrix, and the two matrices are decomposed and
/// interpolated.
pub(super) fn transform(
    a: &[TransformFunction],
    b: &[TransformFunction],
    progress: f64,
) -> Option<Arc<[TransformFunction]>> {
    use TransformFunction as T;
    let count = a.len().max(b.len());
    let pad = |list: &[T], other: &[T], index: usize| {
        list.get(index)
            .cloned()
            .unwrap_or_else(|| identity_like(&other[index]))
    };
    let from: Vec<T> = (0..count).map(|index| pad(a, b, index)).collect();
    let to: Vec<T> = (0..count).map(|index| pad(b, a, index)).collect();
    let mut out = Vec::with_capacity(count);
    let mut index = 0;
    while index < count {
        let function = match (&from[index], &to[index]) {
            (T::Translate(ax, ay), T::Translate(bx, by)) => T::Translate(
                length(ax, bx, progress, false)?,
                length(ay, by, progress, false)?,
            ),
            (T::Scale(ax, ay), T::Scale(bx, by)) => {
                T::Scale(number(*ax, *bx, progress), number(*ay, *by, progress))
            }
            (T::Rotate(a), T::Rotate(b)) => T::Rotate(number(*a, *b, progress)),
            (T::Skew(ax, ay), T::Skew(bx, by)) => {
                T::Skew(number(*ax, *bx, progress), number(*ay, *by, progress))
            }
            (T::Matrix(a), T::Matrix(b)) => T::Matrix(between_matrices(
                a.map(f64::from),
                b.map(f64::from),
                progress,
            )),
            _ => break,
        };
        out.push(function);
        index += 1;
    }
    if index < count {
        let (a, b) = (product(&from[index..])?, product(&to[index..])?);
        out.push(T::Matrix(between_matrices(a, b, progress)));
    }
    Some(out.into())
}

/// The function that does nothing, of the same kind as `function`.
fn identity_like(function: &TransformFunction) -> TransformFunction {
    match function {
        TransformFunction::Translate(..) => TransformFunction::Translate(px(0.0), px(0.0)),
        TransformFunction::Scale(..) => TransformFunction::Scale(1.0, 1.0),
        TransformFunction::Rotate(_) => TransformFunction::Rotate(0.0),
        TransformFunction::Skew(..) => TransformFunction::Skew(0.0, 0.0),
        TransformFunction::Matrix(_) => TransformFunction::Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
    }
}

/// The matrix of all `functions` together. It is none if a translation holds
/// a percentage, which depends on the box.
fn product(functions: &[TransformFunction]) -> Option<Matrix> {
    let mut product = IDENTITY;
    for function in functions {
        let matrix = match function {
            TransformFunction::Translate(x, y) => {
                let px = |value: &LengthPercentage| px_of(value).map(f64::from);
                [1.0, 0.0, 0.0, 1.0, px(x)?, px(y)?]
            }
            TransformFunction::Scale(x, y) => [f64::from(*x), 0.0, 0.0, f64::from(*y), 0.0, 0.0],
            TransformFunction::Rotate(angle) => {
                let (sin, cos) = f64::from(*angle).to_radians().sin_cos();
                [cos, sin, -sin, cos, 0.0, 0.0]
            }
            TransformFunction::Skew(x, y) => {
                let tan = |angle: f32| f64::from(angle).to_radians().tan();
                [1.0, tan(*y), tan(*x), 1.0, 0.0, 0.0]
            }
            TransformFunction::Matrix(matrix) => matrix.map(f64::from),
        };
        product = multiply_matrices(product, matrix);
    }
    Some(product)
}

/// Interpolates two matrices through their decompositions, as CSS Transforms
/// says.
fn between_matrices(a: Matrix, b: Matrix, progress: f64) -> [f32; 6] {
    let mut from = decompose(a);
    let mut to = decompose(b);
    // Turn one by half a turn instead of mirroring both axes on the way.
    if (from.scale[0] < 0.0 && to.scale[1] < 0.0) || (from.scale[1] < 0.0 && to.scale[0] < 0.0) {
        from.scale = from.scale.map(|scale| -scale);
        from.angle += if from.angle < 0.0 { 180.0 } else { -180.0 };
    }
    if from.angle == 0.0 {
        from.angle = 360.0;
    }
    if to.angle == 0.0 {
        to.angle = 360.0;
    }
    // Take the shorter way around.
    if (from.angle - to.angle).abs() > 180.0 {
        if from.angle > to.angle {
            from.angle -= 360.0;
        } else {
            to.angle -= 360.0;
        }
    }
    let mix = |a: f64, b: f64| lerp(a, b, progress);
    let parts = Decomposed {
        translate: [
            mix(from.translate[0], to.translate[0]),
            mix(from.translate[1], to.translate[1]),
        ],
        scale: [
            mix(from.scale[0], to.scale[0]),
            mix(from.scale[1], to.scale[1]),
        ],
        angle: mix(from.angle, to.angle),
        rest: [0, 1, 2, 3].map(|index| mix(from.rest[index], to.rest[index])),
    };
    recompose(&parts).map(finite)
}

/// A matrix taken apart as CSS Transforms says.
struct Decomposed {
    translate: [f64; 2],
    scale: [f64; 2],
    /// The rotation, in degrees.
    angle: f64,
    /// What is left of the first four numbers of the matrix.
    rest: [f64; 4],
}

fn decompose([a, b, c, d, e, f]: Matrix) -> Decomposed {
    let mut row0 = [a, b];
    let mut row1 = [c, d];
    let mut scale = [row0[0].hypot(row0[1]), row1[0].hypot(row1[1])];
    if row0[0] * row1[1] - row0[1] * row1[0] < 0.0 {
        if row0[0] < row1[1] {
            scale[0] = -scale[0];
        } else {
            scale[1] = -scale[1];
        }
    }
    if scale[0] != 0.0 {
        row0 = row0.map(|value| value / scale[0]);
    }
    if scale[1] != 0.0 {
        row1 = row1.map(|value| value / scale[1]);
    }
    let angle = row0[1].atan2(row0[0]);
    if angle != 0.0 {
        // Turn the rows back by the angle, so that `rest` holds no rotation.
        let (sin, cos) = (-row0[1], row0[0]);
        let [m11, m12, m21, m22] = [row0[0], row0[1], row1[0], row1[1]];
        row0 = [cos * m11 + sin * m21, cos * m12 + sin * m22];
        row1 = [-sin * m11 + cos * m21, -sin * m12 + cos * m22];
    }
    Decomposed {
        translate: [e, f],
        scale,
        angle: angle.to_degrees(),
        rest: [row0[0], row0[1], row1[0], row1[1]],
    }
}

fn recompose(parts: &Decomposed) -> Matrix {
    let [m11, m12, m21, m22] = parts.rest;
    let (sin, cos) = sin_cos_degrees(parts.angle);
    // The order is the rest, the rotation, and then the scale.
    let rotated = multiply_matrices(
        [m11, m12, m21, m22, 0.0, 0.0],
        [cos, sin, -sin, cos, 0.0, 0.0],
    );
    let [sx, sy] = parts.scale;
    let scaled = multiply_matrices(rotated, [sx, 0.0, 0.0, sy, 0.0, 0.0]);
    let [ta, tb, tc, td, ..] = scaled;
    [ta, tb, tc, td, parts.translate[0], parts.translate[1]]
}
