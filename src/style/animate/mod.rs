//! CSS animations and transitions.
//!
//! A [`Motion`] holds what runs on one element or pseudo-element. [`apply`]
//! turns the style that the cascade gave into the animated style at one time
//! of the document's clock. The animated style is the style that the element
//! has: its children inherit from it, and layout, paint and hit testing read
//! it like any other.
//!
//! | File | Topic |
//! | --- | --- |
//! | this one | [`Motion`] and [`apply`] |
//! | `motions.rs` | the motions of a document, and sampling them again |
//! | `update.rs` | what a new style of an element starts, keeps and cancels |
//! | `timing.rs` | where an animation is at a local time |
//! | `animation.rs` | one running animation and its events |
//! | `track.rs` | the keyframes of one property |
//! | `transition.rs` | one running transition, and which ones a change starts |
//! | `interpolate/` | the value between two values |
//! | `value.rs` | the value of a property as animations take it |
//! | `event.rs` | the events that a sample queues |
//!
//! # Animations
//!
//! An animation starts at the clock time of the styling that first gives it.
//! At a later styling, an entry of `animation-name` continues the first
//! animation of the same name that no earlier entry has taken:
//!
//! - A new duration, delay, easing function or new keyframes apply to the
//!   running animation.
//! - `animation-play-state: paused` holds its time, and `running` resumes it
//!   from there.
//! - An animation is cancelled if its name leaves the list, or if the element
//!   or an ancestor gets `display: none`, also from an animation.
//! - A name without a `@keyframes` rule runs nothing.
//!
//! The timing follows Web Animations. It is computed in closed form, so a
//! clock that jumps by hours costs one sample.
//!
//! Later animations of the list apply over earlier ones. `!important`
//! declarations win over animations. An animated custom property flips
//! halfway and reaches the `var()`s that read it, because the cascade runs
//! again with its value. Scrollbar parts and `::selection` do not animate, as
//! in Chromium. The other parts of controls do.
//!
//! # Transitions
//!
//! A styling compares two styles of the element for each property that its
//! `transition-*` properties name:
//!
//! - The before-change style is its last style, brought to the clock time. An
//!   element that newly gets a box has the style that its `@starting-style`
//!   rules give, if any of them match.
//! - The after-change style has its animations applied. It inherits from its
//!   parent's style without the motions of the parent and its ancestors.
//!
//! As CSS Transitions says, a difference starts a transition, reverses one in
//! a shortened time, retargets one from its current value, or cancels one.
//! Discrete values transition only with `allow-discrete`. An element with
//! `display: none` keeps its box while a transition of `display` runs.
//! Transitions apply over everything, also over `!important` declarations.

mod animation;
mod event;
mod interpolate;
mod motions;
#[cfg(test)]
mod tests;
mod timing;
mod track;
mod transition;
mod update;
mod value;

pub(super) use animation::declares_animation;
pub(crate) use event::MotionEvent;
pub use interpolate::interpolate;
pub(crate) use motions::Motions;
pub(super) use transition::declares_transition;
pub(super) use update::{BoxState, MotionContext};

use std::time::Duration;

use super::{ComputedStyle, computed::Units, styler::FinishContext};
use crate::css::{PropertyId, PropertyValue};
use animation::Animation;
use track::Frame;
use transition::Transition;
use value::{animated_value, resolved};

/// The animations and transitions that run on one element or pseudo-element,
/// with what [`apply`] needs to finish the animated style.
#[derive(Clone, Debug)]
pub struct Motion {
    animations: Vec<Animation>,
    /// The transition of `color` comes first.
    transitions: Vec<Transition>,
    /// The style that the cascade gave.
    base: ComputedStyle,
    /// The longhands that an `!important` declaration set.
    important: Vec<PropertyId>,
    finish: FinishContext,
}

impl Motion {
    /// How many animations and transitions it runs.
    fn len(&self) -> usize {
        self.animations.len() + self.transitions.len()
    }
}

/// The style `base` of an element or pseudo-element with the animations and
/// transitions of `motion` applied at the clock time `now`.
pub fn apply(base: &ComputedStyle, motion: &Motion, now: Duration) -> ComputedStyle {
    apply_at(base, motion, now.as_secs_f64())
}

/// [`apply`] at a clock time in seconds.
fn apply_at(base: &ComputedStyle, motion: &Motion, now: f64) -> ComputedStyle {
    let mut animated = AnimatedStyle {
        style: base.clone(),
        base,
        units: Units::of_computed_values(motion.finish.scale),
        is_changed: false,
        changes_display: false,
    };
    for animation in &motion.animations {
        let sample = animation.sample(now);
        let Some(progress) = sample.progress else {
            continue;
        };
        for track in &animation.tracks.longhands {
            let property = &track.property;
            if motion.important.contains(property) {
                continue;
            }
            let interval = track.interval(progress, sample.before);
            let end = |frame: &Frame<PropertyValue>| match &frame.value {
                Some(value) => resolved(value, animated.style.color),
                None => animated_value(&animated.style, property),
            };
            let (from, to) = (end(interval.from), end(interval.to));
            animated.set(property, &interpolate(property, &from, &to, interval.eased));
        }
    }
    for transition in &motion.transitions {
        let Some(eased) = transition.progress(now) else {
            continue;
        };
        let property = &transition.property;
        let from = resolved(&transition.from, animated.style.color);
        let to = resolved(&transition.to, animated.style.color);
        animated.set(property, &interpolate(property, &from, &to, eased));
    }
    animated.finish(motion.finish)
}

/// A style while animated values are set on it.
struct AnimatedStyle<'a> {
    style: ComputedStyle,
    /// The style before any of them.
    base: &'a ComputedStyle,
    units: Units,
    is_changed: bool,
    changes_display: bool,
}

impl AnimatedStyle<'_> {
    fn set(&mut self, property: &PropertyId, value: &PropertyValue) {
        self.style.apply(property, value, self.base, &self.units);
        if *property == PropertyId::Color {
            self.style.recolor();
        }
        self.is_changed = true;
        self.changes_display |= *property == PropertyId::Display;
    }

    fn finish(mut self, context: FinishContext) -> ComputedStyle {
        if self.is_changed {
            let was_inline = self.style.was_inline;
            self.style.finish_boxes(context.flex_item, context.root);
            if !self.changes_display {
                // `display` was blockified before, so what it was then is only
                // known from the style of the cascade.
                self.style.was_inline = was_inline;
            }
        }
        self.style
    }
}
