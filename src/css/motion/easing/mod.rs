//! Easing functions such as `ease-in` and `cubic-bezier()`.

mod curve;
mod syntax;
#[cfg(test)]
mod tests;

use std::sync::Arc;

pub(in crate::css) use syntax::parse_easing;

/// An easing function. It maps the progress of a transition or an animation to
/// the progress of its values.
#[derive(Clone, PartialEq, Debug)]
pub enum Easing {
    /// `linear`.
    Linear,
    /// `ease`.
    Ease,
    /// `ease-in`.
    EaseIn,
    /// `ease-out`.
    EaseOut,
    /// `ease-in-out`.
    EaseInOut,
    /// `cubic-bezier(x1, y1, x2, y2)`. Both x are from 0 to 1.
    CubicBezier(f32, f32, f32, f32),
    /// `steps(count, position)`.
    Steps(u32, StepPosition),
    /// `linear(...)`: at least two points in order. Input positions that the
    /// source leaves out are filled in.
    LinearFunction(Arc<[LinearStop]>),
}

/// Where the jumps of `steps()` are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StepPosition {
    /// `jump-start`.
    JumpStart,
    /// `start`, another way to write `jump-start`.
    Start,
    /// `jump-end` or `end`, the default.
    End,
    /// `jump-none`.
    JumpNone,
    /// `jump-both`.
    JumpBoth,
}

/// A point of a `linear()` easing function.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LinearStop {
    /// The output progress.
    pub output: f32,
    /// The input progress, 1 for `100%`.
    pub input: f32,
}

impl Easing {
    /// The output progress at `progress`, as the CSS Easing standard defines
    /// it.
    ///
    /// `before_flag` says whether the progress is before the start of the
    /// interval. A step that jumps at the start then does not jump yet.
    /// Progress outside 0 to 1 extrapolates a cubic Bézier along the tangents
    /// at its ends, and a `linear()` along its outer points.
    pub fn at(&self, progress: f64, before_flag: bool) -> f64 {
        let progress = if progress.is_nan() { 0.0 } else { progress };
        match self {
            Easing::Linear => progress,
            Easing::Ease => curve::bezier(0.25, 0.1, 0.25, 1.0, progress),
            Easing::EaseIn => curve::bezier(0.42, 0.0, 1.0, 1.0, progress),
            Easing::EaseOut => curve::bezier(0.0, 0.0, 0.58, 1.0, progress),
            Easing::EaseInOut => curve::bezier(0.42, 0.0, 0.58, 1.0, progress),
            &Easing::CubicBezier(x1, y1, x2, y2) => curve::bezier(
                f64::from(x1),
                f64::from(y1),
                f64::from(x2),
                f64::from(y2),
                progress,
            ),
            &Easing::Steps(count, position) => curve::steps(count, position, progress, before_flag),
            Easing::LinearFunction(stops) => curve::linear(stops, progress),
        }
    }
}
