//! CSS transitions: one running transition, and which of them a change of
//! style starts, reverses, retargets and cancels. This follows CSS
//! Transitions and Chromium.

use std::collections::HashMap;

use super::{
    MotionEvent,
    interpolate::transitionable,
    timing::{Phase, Timing, decimal, finite_seconds},
    value::{resolved, unresolved_value},
};
use crate::{
    Owner,
    css::{
        PropertyId, PropertyValue,
        motion::{
            Direction, Easing, FillMode, TransitionBehavior, TransitionProperty, TransitionSpec,
            animatable,
        },
    },
    interact::EventKind,
    style::ComputedStyle,
};

/// A running transition of one property.
#[derive(Clone, Debug)]
pub(super) struct Transition {
    pub(super) property: PropertyId,
    /// The value it starts from. `currentcolor` stays the keyword and follows
    /// the element's `color`.
    pub(super) from: PropertyValue,
    /// The value it ends at, with `currentcolor` as in `from`.
    pub(super) to: PropertyValue,
    /// A transition back to this value reverses this one, and runs in a
    /// shortened time.
    reversing_from: PropertyValue,
    /// By what the `transition-duration` is multiplied, from 0 to 1. It is
    /// below 1 if this transition reverses another one.
    duration_factor: f64,
    timing: Timing,
    easing: Easing,
    /// The clock time at which its local time was 0.
    start: f64,
    /// The styling pass that started it, which orders its events.
    generation: u64,
    /// The phase of its last sample. It is none before the first.
    last: Option<Phase>,
}

impl Transition {
    /// A transition of `property` that starts with `change`.
    fn new(
        property: PropertyId,
        values: TransitionValues,
        spec: &TransitionSpec,
        duration_factor: f64,
        change: &StyleChange<'_>,
    ) -> Transition {
        let (duration, delay) = times(spec);
        Transition {
            property,
            from: values.from,
            to: values.to,
            reversing_from: values.reversing_from,
            duration_factor,
            timing: Timing {
                duration: duration * duration_factor,
                delay: if delay < 0.0 {
                    delay * duration_factor
                } else {
                    delay
                },
                iterations: 1.0,
                direction: Direction::Normal,
                fill: FillMode::Backwards,
            },
            easing: spec.easing.clone(),
            start: change.now,
            generation: change.generation,
            last: None,
        }
    }

    /// Its eased progress at `now`, or none while it has no effect.
    pub(super) fn progress(&self, now: f64) -> Option<f64> {
        let sample = self.timing.sample(now - self.start);
        let progress = sample.progress?;
        Some(self.easing.at(progress, sample.before))
    }

    /// Whether it had ended at its last sample.
    pub(super) fn has_ended(&self) -> bool {
        self.last == Some(Phase::After)
    }

    /// The duration factor of a transition that reverses this one at `now`:
    /// how much of the way this one has come.
    fn reversed_duration_factor(&self, now: f64) -> f64 {
        let eased = self.progress(now).unwrap_or(0.0);
        let factor = eased * self.duration_factor + 1.0 - self.duration_factor;
        let factor = factor.abs().clamp(0.0, 1.0);
        if factor.is_finite() { factor } else { 1.0 }
    }

    /// Samples it at `now` and queues the events of its phase change.
    pub(super) fn advance(&mut self, owner: Owner, now: f64, events: &mut Vec<MotionEvent>) {
        let sample = self.timing.sample(now - self.start);
        // The elapsed times at both ends of the active interval. A negative
        // delay skips the start of it.
        let interval_end = sample.active_duration;
        let interval_start = (-self.timing.delay).min(interval_end).max(0.0);
        let run = (EventKind::TransitionRun, interval_start);
        let start = (EventKind::TransitionStart, interval_start);
        let end = (EventKind::TransitionEnd, interval_end);
        let queued: &[(EventKind, f64)] = match (self.last, sample.phase) {
            (None, Phase::Before) => &[run],
            (None, Phase::Active) => &[run, start],
            (None, Phase::After) => &[run, start, end],
            (Some(Phase::Before), Phase::Active) => &[start],
            (Some(Phase::Before), Phase::After) => &[start, end],
            (Some(Phase::Active), Phase::After) => &[end],
            _ => &[],
        };
        let queued = queued.iter();
        events.extend(queued.map(|&(kind, elapsed)| self.event(owner, kind, elapsed)));
        self.last = Some(sample.phase);
    }

    /// Cancels it at `now`. It is sampled a last time, and sends
    /// `transitioncancel` with its active time unless it has ended by then.
    pub(super) fn cancel(mut self, owner: Owner, now: f64, events: &mut Vec<MotionEvent>) {
        if self.last.is_none() {
            return;
        }
        self.advance(owner, now, events);
        if self.has_ended() {
            return;
        }
        let active_time = now - self.start - self.timing.delay;
        let elapsed = active_time.clamp(0.0, self.timing.duration.max(0.0));
        events.push(self.event(owner, EventKind::TransitionCancel, elapsed));
    }

    fn event(&self, owner: Owner, kind: EventKind, elapsed: f64) -> MotionEvent {
        MotionEvent {
            owner,
            kind,
            name: self.property.name().into(),
            elapsed: finite_seconds(elapsed),
            first: false,
            position: 0,
            generation: self.generation,
        }
    }
}

/// The values of a new transition, as the fields of [`Transition`] say.
struct TransitionValues {
    from: PropertyValue,
    to: PropertyValue,
    reversing_from: PropertyValue,
}

/// The duration and delay of `spec`, in seconds, as the clock counts them.
fn times(spec: &TransitionSpec) -> (f64, f64) {
    (decimal(spec.duration).max(0.0), decimal(spec.delay))
}

/// Whether `spec` takes any time. A transition that does not never starts.
fn takes_time(spec: &TransitionSpec) -> bool {
    let (duration, delay) = times(spec);
    duration + delay > 0.0
}

/// Whether one of `specs` may start a transition.
pub(in crate::style) fn declares_transition(specs: &[TransitionSpec]) -> bool {
    specs
        .iter()
        .any(|spec| spec.property != TransitionProperty::None && takes_time(spec))
}

/// Whether `specs` let an element that gets `display: none` keep its box for
/// a transition of `display`.
pub(super) fn keeps_box(specs: &[TransitionSpec]) -> bool {
    specs_by_property(specs)
        .get(&PropertyId::Display)
        .is_some_and(|spec| spec.behavior == TransitionBehavior::AllowDiscrete && takes_time(spec))
}

/// The entry of `specs` for each property: the last one that names it.
fn specs_by_property(specs: &[TransitionSpec]) -> HashMap<PropertyId, &TransitionSpec> {
    let mut found = HashMap::new();
    for spec in specs {
        let longhands = match &spec.property {
            TransitionProperty::All => PropertyId::LONGHANDS,
            TransitionProperty::Longhand(property) => std::slice::from_ref(property),
            TransitionProperty::Shorthand(shorthand) => shorthand.longhands(),
            _ => &[],
        };
        let animated = longhands
            .iter()
            .filter(|property| property.index().is_some() && animatable(property));
        found.extend(animated.map(|property| (property.clone(), spec)));
    }
    found
}

/// A change of an element's style, which transitions may follow.
pub(super) struct StyleChange<'c> {
    /// The before-change style.
    pub(super) before: &'c ComputedStyle,
    /// The after-change style.
    pub(super) after: &'c ComputedStyle,
    /// The transitions that the new style declares.
    pub(super) specs: &'c [TransitionSpec],
    /// The clock time, in seconds.
    pub(super) now: f64,
    /// The number of the styling pass.
    pub(super) generation: u64,
    /// How many transitions may start before the document runs too many.
    pub(super) room: usize,
    /// The transitions that ended since the last styling. None starts again
    /// to the end value of one of these.
    pub(super) completed: &'c [Transition],
}

/// What a change of style does to the transitions of an element.
#[derive(Default)]
pub(super) struct Update {
    /// The transitions that run from now on, that of `color` first.
    pub(super) running: Vec<Transition>,
    pub(super) cancelled: Vec<Transition>,
    /// Whether one did not start because there was no room.
    pub(super) left_out: bool,
}

/// Brings `old`, the transitions of an element, in line with `change`.
pub(super) fn update(old: Vec<Transition>, change: &StyleChange<'_>) -> Update {
    let specs = specs_by_property(change.specs);
    let mut properties: Vec<PropertyId> = specs.keys().cloned().collect();
    properties.extend(old.iter().map(|transition| transition.property.clone()));
    properties.sort_by_key(|property| property.index());
    properties.dedup();

    let mut old: Vec<Option<Transition>> = old.into_iter().map(Some).collect();
    let mut update = Update::default();
    let mut room = change.room;
    let is_same_style = change.before == change.after;
    for property in &properties {
        let running = old
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|t| t.property == *property))
            .and_then(Option::take);
        let Some(spec) = specs.get(property) else {
            update.cancelled.extend(running);
            continue;
        };
        if running.is_none() && is_same_style {
            continue;
        }
        let current = unresolved_value(change.before, property);
        let target = unresolved_value(change.after, property);
        if running.as_ref().is_some_and(|t| t.to == target) {
            update.running.extend(running);
            continue;
        }
        let started = change
            .starts(property, spec, &current, &target)
            .then(|| start(change, property, spec, running.as_ref(), current, target));
        update.cancelled.extend(running);
        match started {
            None => {}
            Some(_) if room == 0 => update.left_out = true,
            Some(transition) => {
                room -= 1;
                update.running.push(transition);
            }
        }
    }
    // `currentcolor` in the other properties follows `color`.
    update
        .running
        .sort_by_key(|transition| transition.property != PropertyId::Color);
    update
}

impl StyleChange<'_> {
    /// Whether `property` transitions from `current` to `target` as `spec`
    /// says.
    fn starts(
        &self,
        property: &PropertyId,
        spec: &TransitionSpec,
        current: &PropertyValue,
        target: &PropertyValue,
    ) -> bool {
        let is_completed = || {
            let mut completed = self.completed.iter();
            completed.any(|done| done.property == *property && done.to == *target)
        };
        let is_allowed = || {
            spec.behavior == TransitionBehavior::AllowDiscrete
                || transitionable(
                    property,
                    &resolved(current, self.before.color),
                    &resolved(target, self.after.color),
                )
        };
        current != target && takes_time(spec) && !is_completed() && is_allowed()
    }
}

/// The transition of `property` from `current` to `target`. It replaces
/// `running`, and is shorter if it reverses that one.
fn start(
    change: &StyleChange<'_>,
    property: &PropertyId,
    spec: &TransitionSpec,
    running: Option<&Transition>,
    current: PropertyValue,
    target: PropertyValue,
) -> Transition {
    let reversed = running.filter(|transition| transition.reversing_from == target);
    let (reversing_from, duration_factor) = match reversed {
        Some(transition) => (
            transition.to.clone(),
            transition.reversed_duration_factor(change.now),
        ),
        None => (current.clone(), 1.0),
    };
    let values = TransitionValues {
        from: current,
        to: target,
        reversing_from,
    };
    Transition::new(property.clone(), values, spec, duration_factor, change)
}
