//! The curves of the easing functions, which give the output progress for an
//! input progress.

use super::{LinearStop, StepPosition};

/// How close to the wanted x the solver of [`bezier`] gets.
const EPSILON: f64 = 1e-7;

/// The y of the cubic Bézier from (0, 0) to (1, 1) with these control points
/// at the x `progress`, as Chromium solves it. Outside 0 to 1 the curve goes
/// on along the tangent at the nearer end.
pub(super) fn bezier(x1: f64, y1: f64, x2: f64, y2: f64, progress: f64) -> f64 {
    if progress < 0.0 {
        return start_slope(x1, y1, x2, y2) * progress;
    }
    if progress > 1.0 {
        // The end of the curve is the start of the curve turned by 180
        // degrees.
        let slope = start_slope(1.0 - x2, 1.0 - y2, 1.0 - x1, 1.0 - y1);
        return 1.0 + slope * (progress - 1.0);
    }
    // Polynomial coefficients of x(t) and y(t).
    let (cx, cy) = (3.0 * x1, 3.0 * y1);
    let (bx, by) = (3.0 * (x2 - x1) - cx, 3.0 * (y2 - y1) - cy);
    let (ax, ay) = (1.0 - cx - bx, 1.0 - cy - by);
    let x_at = |t: f64| ((ax * t + bx) * t + cx) * t;
    let y_at = |t: f64| ((ay * t + by) * t + cy) * t;
    // Newton's method usually finds t within a few steps.
    let mut t = progress;
    for _ in 0..8 {
        let error = x_at(t) - progress;
        if error.abs() < EPSILON {
            return y_at(t);
        }
        let slope = (3.0 * ax * t + 2.0 * bx) * t + cx;
        if slope.abs() < 1e-6 {
            break;
        }
        t -= error / slope;
    }
    y_at(bisect(x_at, progress))
}

/// The slope of the tangent at the start of a cubic Bézier with these control
/// points. A control point on the start gives no direction, so the next point
/// takes its place. The slope is 0 where the tangent is vertical.
fn start_slope(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    if x1 > 0.0 {
        y1 / x1
    } else if y1 == 0.0 && x2 > 0.0 {
        y2 / x2
    } else if y1 == 0.0 && y2 == 0.0 {
        1.0
    } else {
        0.0
    }
}

/// The t from 0 to 1 at which `x_at`, which rises from 0 to 1, is `x`.
fn bisect(x_at: impl Fn(f64) -> f64, x: f64) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    let mut t = x;
    for _ in 0..64 {
        let at_t = x_at(t);
        if (at_t - x).abs() < EPSILON {
            break;
        }
        if at_t < x {
            low = t;
        } else {
            high = t;
        }
        t = (low + high) / 2.0;
    }
    t
}

/// The output of `steps(count, position)` at `progress`, by the algorithm of
/// the CSS Easing standard. See [`Easing::at`](super::Easing::at) for
/// `before_flag`.
pub(super) fn steps(count: u32, position: StepPosition, progress: f64, before_flag: bool) -> f64 {
    let count = f64::from(count);
    let mut step = (progress * count).floor();
    if matches!(
        position,
        StepPosition::JumpStart | StepPosition::Start | StepPosition::JumpBoth
    ) {
        step += 1.0;
    }
    if before_flag && (progress * count).fract() == 0.0 {
        step -= 1.0;
    }
    if progress >= 0.0 && step < 0.0 {
        step = 0.0;
    }
    let jumps = match position {
        StepPosition::JumpBoth => count + 1.0,
        StepPosition::JumpNone => count - 1.0,
        _ => count,
    };
    if progress <= 1.0 && step > jumps {
        step = jumps;
    }
    step / jumps
}

/// The output of `linear()` with the points `stops` at `progress`, as the CSS
/// Easing standard computes it.
pub(super) fn linear(stops: &[LinearStop], progress: f64) -> f64 {
    let Some(last) = stops.len().checked_sub(1).filter(|&last| last > 0) else {
        return progress;
    };
    let mut a = stops
        .iter()
        .rposition(|stop| f64::from(stop.input) <= progress)
        .unwrap_or(0);
    if a == last {
        a -= 1;
    }
    let (from, to) = (stops[a], stops[a + 1]);
    if from.input == to.input {
        return f64::from(to.output);
    }
    // In f64, because the difference of two f32 near their limits overflows an
    // f32.
    let along = (progress - f64::from(from.input)) / (f64::from(to.input) - f64::from(from.input));
    f64::from(from.output) + along * (f64::from(to.output) - f64::from(from.output))
}
