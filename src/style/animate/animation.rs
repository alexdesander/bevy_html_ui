//! One running animation, and the events it sends.

use smol_str::SmolStr;

use super::{
    MotionEvent,
    timing::{Phase, Sample, Timing, finite_seconds},
    track::Tracks,
};
use crate::{
    Owner,
    css::{
        PropertyId,
        motion::{AnimationSpec, PlayState},
    },
    interact::EventKind,
    style::{StyleOrigin, variables::CustomOverride},
};

/// Whether one of `specs` names an animation.
pub(in crate::style) fn declares_animation(specs: &[AnimationSpec]) -> bool {
    specs.iter().any(|spec| spec.name.is_some())
}

/// An animation that runs on an element or pseudo-element.
#[derive(Clone, Debug)]
pub(super) struct Animation {
    pub(super) name: SmolStr,
    /// Its place in `animation-name`.
    pub(super) position: usize,
    timing: Timing,
    clock: LocalClock,
    /// The sheet of its `@keyframes`.
    source: StyleOrigin,
    pub(super) tracks: Tracks,
    /// Where it was at its last sample. It is none before the first.
    last: Option<LastSample>,
}

/// Where the local time of an animation comes from, in seconds.
#[derive(Clone, Copy, Debug)]
enum LocalClock {
    /// It runs, and its local time was 0 at this clock time.
    Running { start: f64 },
    /// It is paused at this local time.
    Paused { local: f64 },
}

/// What the next sample compares with to find the events to send.
#[derive(Clone, Copy, Debug)]
struct LastSample {
    phase: Phase,
    iteration: f64,
}

impl Animation {
    /// An animation that starts at the clock time `now`. Its keyframes are
    /// computed later.
    pub(super) fn new(
        name: SmolStr,
        spec: &AnimationSpec,
        source: StyleOrigin,
        now: f64,
    ) -> Animation {
        Animation {
            name,
            position: 0,
            timing: Timing::of(spec),
            clock: match spec.play_state {
                PlayState::Running => LocalClock::Running { start: now },
                PlayState::Paused => LocalClock::Paused { local: 0.0 },
            },
            source,
            tracks: Tracks::default(),
            last: None,
        }
    }

    /// Takes the timing and the play state of `spec`, and that its keyframes
    /// are in `source`.
    pub(super) fn update(&mut self, spec: &AnimationSpec, source: StyleOrigin, now: f64) {
        self.source = source;
        self.timing = Timing::of(spec);
        self.clock = match (self.clock, spec.play_state) {
            (LocalClock::Running { start }, PlayState::Paused) => {
                LocalClock::Paused { local: now - start }
            }
            (LocalClock::Paused { local }, PlayState::Running) => {
                LocalClock::Running { start: now - local }
            }
            (clock, _) => clock,
        };
    }

    fn local_time(&self, now: f64) -> f64 {
        match self.clock {
            LocalClock::Running { start } => now - start,
            LocalClock::Paused { local } => local,
        }
    }

    fn is_paused(&self) -> bool {
        matches!(self.clock, LocalClock::Paused { .. })
    }

    pub(super) fn sample(&self, now: f64) -> Sample {
        self.timing.sample(self.local_time(now))
    }

    /// Whether a later clock time may change what it shows or sends.
    pub(super) fn is_live(&self) -> bool {
        !self.is_paused() && self.last.is_some_and(|last| last.phase != Phase::After)
    }

    /// Samples it at `now` and queues the events of its phase change.
    /// `loading` says whether this is the document's first styling.
    pub(super) fn advance(
        &mut self,
        owner: Owner,
        now: f64,
        loading: bool,
        events: &mut Vec<MotionEvent>,
    ) {
        let sample = self.sample(now);
        let first =
            loading && self.last.is_none() && (sample.phase == Phase::After || self.is_paused());
        let mut queue = |kind: EventKind, elapsed: f64| {
            events.push(MotionEvent {
                first,
                ..self.event(owner, kind, elapsed)
            });
        };
        let (start, iteration, end) = (
            EventKind::AnimationStart,
            EventKind::AnimationIteration,
            EventKind::AnimationEnd,
        );
        // The elapsed times at both ends of the active interval. A negative
        // delay skips the start of it.
        let interval_start = (-self.timing.delay).min(sample.active_duration).max(0.0);
        let interval_end = sample.active_duration.max(0.0);
        match (self.last.map(|last| last.phase), sample.phase) {
            (None | Some(Phase::Before), Phase::Active) => queue(start, interval_start),
            (None | Some(Phase::Before), Phase::After) => {
                queue(start, interval_start);
                queue(end, interval_end);
            }
            (Some(Phase::Active), Phase::Before) => queue(end, interval_start),
            // One event, however many iterations the step crosses.
            (Some(Phase::Active), Phase::Active)
                if self
                    .last
                    .is_some_and(|last| last.iteration != sample.iteration) =>
            {
                let elapsed = sample.iteration * self.timing.duration;
                queue(iteration, finite_seconds(elapsed));
            }
            (Some(Phase::Active), Phase::After) => queue(end, interval_end),
            (Some(Phase::After), Phase::Active) => queue(start, interval_end),
            (Some(Phase::After), Phase::Before) => {
                queue(start, interval_end);
                queue(end, interval_start);
            }
            _ => {}
        }
        self.last = Some(LastSample {
            phase: sample.phase,
            iteration: sample.iteration,
        });
    }

    /// Queues `animationcancel`, unless the animation has ended or was never
    /// sampled.
    pub(super) fn cancel(&self, owner: Owner, now: f64, events: &mut Vec<MotionEvent>) {
        let is_unfinished = self.last.is_some_and(|last| last.phase != Phase::After);
        if is_unfinished {
            // Chromium gives the current time of the animation, with its
            // delay.
            let elapsed = finite_seconds(self.local_time(now).max(0.0));
            events.push(self.event(owner, EventKind::AnimationCancel, elapsed));
        }
    }

    fn event(&self, owner: Owner, kind: EventKind, elapsed: f64) -> MotionEvent {
        MotionEvent {
            owner,
            kind,
            name: self.name.clone(),
            elapsed,
            first: false,
            position: self.position,
            generation: 0,
        }
    }

    /// Adds the values of its custom properties at `now` to `overrides`. They
    /// replace those of earlier animations.
    pub(super) fn add_custom_overrides(&self, now: f64, overrides: &mut Vec<CustomOverride>) {
        let sample = self.sample(now);
        let Some(progress) = sample.progress else {
            return;
        };
        for track in &self.tracks.custom {
            let PropertyId::Custom(name) = &track.property else {
                continue;
            };
            let interval = track.interval(progress, sample.before);
            // Custom properties do not interpolate: they flip halfway.
            let frame = if interval.eased < 0.5 {
                interval.from
            } else {
                interval.to
            };
            overrides.retain(|other| other.name != *name);
            if let Some(value) = &frame.value {
                overrides.push(CustomOverride {
                    name: name.clone(),
                    value: value.clone(),
                    source: self.source,
                });
            }
        }
    }
}
