//! Smooth scrolling: how a scroll moves, and the course of a [`Glide`].

use std::time::Duration;

/// How a scroll from Rust moves its scroll container.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum ScrollBehavior {
    /// As the `scroll-behavior` of the scroll container says: `smooth` glides,
    /// `auto` jumps.
    #[default]
    Auto,
    /// At once.
    Instant,
    /// In a glide on the document's real clock, as the scrolls of the user do
    /// with [`set_smooth_scrolling`](crate::Document::set_smooth_scrolling) on.
    Smooth,
}

/// How long a glide over at most [`SHORT_GLIDE`] takes, such as one wheel step.
const SHORT_DURATION: Duration = Duration::from_millis(150);

/// How long a glide over [`LONG_GLIDE`] or more takes.
const LONG_DURATION: Duration = Duration::from_millis(300);

/// Three wheel lines, in CSS px.
const SHORT_GLIDE: f32 = 120.0;

/// In CSS px.
const LONG_GLIDE: f32 = 1120.0;

/// A smooth scroll of one scroll container, on an ease-out cubic curve.
///
/// A further scroll during a glide replaces it by a new one, from where it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Glide {
    from: (f32, f32),
    pub(crate) to: (f32, f32),
    /// The real time it started at.
    start: Duration,
    duration: Duration,
}

impl Glide {
    /// A glide between two scroll offsets, starting at the real time `start`.
    /// Its duration grows with the distance.
    pub(crate) fn new(from: (f32, f32), to: (f32, f32), start: Duration) -> Glide {
        let gap = |from: f32, to: f32| f64::from(to) - f64::from(from);
        let distance = gap(from.0, to.0).hypot(gap(from.1, to.1));
        let past = (distance - f64::from(SHORT_GLIDE)) / f64::from(LONG_GLIDE - SHORT_GLIDE);
        let duration =
            SHORT_DURATION + (LONG_DURATION - SHORT_DURATION).mul_f64(past.clamp(0.0, 1.0));
        Glide {
            from,
            to,
            start,
            duration,
        }
    }

    /// The scroll offset at the real time `now`, and whether the glide is done.
    pub(crate) fn at(&self, now: Duration) -> ((f32, f32), bool) {
        let elapsed = now.saturating_sub(self.start);
        if elapsed >= self.duration {
            return (self.to, true);
        }
        let t = elapsed.as_secs_f64() / self.duration.as_secs_f64();
        let eased = 1.0 - (1.0 - t).powi(3);
        let mix = |from: f32, to: f32| {
            (f64::from(from) + (f64::from(to) - f64::from(from)) * eased) as f32
        };
        let offset = (mix(self.from.0, self.to.0), mix(self.from.1, self.to.1));
        (offset, false)
    }
}
