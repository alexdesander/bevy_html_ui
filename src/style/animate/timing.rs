//! Where an animation or a transition is at a local time, as Web Animations
//! computes it.

use crate::css::motion::{AnimationSpec, Direction, FillMode, Iterations};

/// The timing of an animation or a transition, in seconds.
#[derive(Clone, Copy, Debug)]
pub(super) struct Timing {
    /// How long one iteration takes.
    pub(super) duration: f64,
    pub(super) delay: f64,
    /// Infinite for `infinite`.
    pub(super) iterations: f64,
    pub(super) direction: Direction,
    pub(super) fill: FillMode,
}

/// Where a local time is relative to the active interval, which is the time
/// after the delay that all iterations together take.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Phase {
    Before,
    Active,
    After,
}

/// Where an animation or a transition is at a local time.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sample {
    pub(super) phase: Phase,
    /// The progress into the current iteration from 0 to 1, with the direction
    /// applied. It is none while the animation has no effect.
    pub(super) progress: Option<f64>,
    /// The number of the current iteration, from 0 on.
    pub(super) iteration: f64,
    /// The before flag of easing functions, which `steps()` reads.
    pub(super) before: bool,
    /// The length of the active interval, in seconds.
    pub(super) active_duration: f64,
}

impl Timing {
    pub(super) fn of(spec: &AnimationSpec) -> Timing {
        Timing {
            duration: decimal(spec.duration).max(0.0),
            delay: decimal(spec.delay),
            iterations: match spec.iterations {
                Iterations::Count(count) => decimal(count).max(0.0),
                Iterations::Infinite => f64::INFINITY,
            },
            direction: spec.direction,
            fill: spec.fill,
        }
    }

    /// Where it is at the local time `local`, which is 0 when it starts.
    pub(super) fn sample(&self, local: f64) -> Sample {
        let active_duration = self.active_duration();
        let phase = self.phase(local, active_duration);
        let mut sample = Sample {
            phase,
            progress: None,
            iteration: 0.0,
            before: false,
            active_duration,
        };
        let Some(active) = self.active_time(local, phase, active_duration) else {
            return sample;
        };
        let overall = self.overall_progress(active, phase);
        let mut progress = if overall.is_infinite() {
            0.0
        } else {
            overall.rem_euclid(1.0)
        };
        // The end of the last iteration is its own end, not the start of
        // another iteration.
        if progress == 0.0
            && phase != Phase::Before
            && is_close(active, active_duration)
            && self.iterations != 0.0
        {
            progress = 1.0;
        }
        let iteration = if phase == Phase::After && self.iterations.is_infinite() {
            f64::INFINITY
        } else if progress == 1.0 {
            overall.floor() - 1.0
        } else {
            overall.floor()
        };
        let is_forward = self.runs_forward(iteration);
        sample.iteration = iteration;
        sample.progress = Some(if is_forward { progress } else { 1.0 - progress });
        sample.before = match phase {
            Phase::Before => is_forward,
            Phase::Active => false,
            Phase::After => !is_forward,
        };
        sample
    }

    fn active_duration(&self) -> f64 {
        // Zero times infinity is not a number.
        if self.duration == 0.0 || self.iterations == 0.0 {
            0.0
        } else {
            self.duration * self.iterations
        }
    }

    fn phase(&self, local: f64, active_duration: f64) -> Phase {
        let end = (self.delay + active_duration).max(0.0);
        let active_start = self.delay.min(end).max(0.0);
        let active_end = (self.delay + active_duration).min(end).max(0.0);
        if local < active_start && !is_close(local, active_start) {
            Phase::Before
        } else if local > active_end || is_close(local, active_end) {
            Phase::After
        } else {
            Phase::Active
        }
    }

    /// The time into the active interval, or none where the animation has no
    /// effect: before or after the interval without a matching fill mode.
    fn active_time(&self, local: f64, phase: Phase, active_duration: f64) -> Option<f64> {
        let fills_backwards = matches!(self.fill, FillMode::Backwards | FillMode::Both);
        let fills_forwards = matches!(self.fill, FillMode::Forwards | FillMode::Both);
        let time = local - self.delay;
        match phase {
            Phase::Before => fills_backwards.then(|| time.max(0.0)),
            Phase::Active => Some(time.clamp(0.0, active_duration)),
            Phase::After if is_close(time, active_duration) => {
                fills_forwards.then_some(active_duration)
            }
            Phase::After => fills_forwards.then(|| time.clamp(0.0, active_duration)),
        }
    }

    /// How many iterations are done at the time `active` into the active
    /// interval, with the fraction of the current one.
    fn overall_progress(&self, active: f64, phase: Phase) -> f64 {
        if self.duration == 0.0 {
            return if phase == Phase::Before {
                0.0
            } else {
                self.iterations
            };
        }
        let overall = active / self.duration;
        let whole = overall.round();
        if is_close(active, whole * self.duration) {
            whole
        } else {
            overall
        }
    }

    fn runs_forward(&self, iteration: f64) -> bool {
        let is_even = |number: f64| number.is_infinite() || number.rem_euclid(2.0) == 0.0;
        match self.direction {
            Direction::Normal => true,
            Direction::Reverse => false,
            Direction::Alternate => is_even(iteration),
            Direction::AlternateReverse => is_even(iteration + 1.0),
        }
    }
}

/// Whether two times in seconds count as the same, as Chromium compares them.
fn is_close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6
}

/// The `f64` that the decimal form of `value` reads as.
///
/// It turns the `f32` of `100ms` into 0.1, so that times written in
/// milliseconds meet a clock that counts in milliseconds exactly.
pub(super) fn decimal(value: f32) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.to_string().parse().unwrap_or(0.0)
}

/// `seconds`, or 0 if it is not finite.
pub(super) fn finite_seconds(seconds: f64) -> f64 {
    if seconds.is_finite() { seconds } else { 0.0 }
}
