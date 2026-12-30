//! The events that a sample of a motion queues.

use smol_str::SmolStr;

use crate::{Owner, interact::EventKind};

/// An event of an animation or a transition.
///
/// The fields after `elapsed` decide the order in which the events of one
/// styling are sent.
#[derive(Clone, Debug)]
pub(crate) struct MotionEvent {
    /// The element or pseudo-element that is animated.
    pub(crate) owner: Owner,
    pub(crate) kind: EventKind,
    /// The name of the animation, or the property of the transition.
    pub(crate) name: SmolStr,
    /// The elapsed time of the event, in seconds.
    pub(crate) elapsed: f64,
    /// Whether the animation was paused or had ended at its first sample, in
    /// the document's first styling. Chromium sends such events first.
    pub(crate) first: bool,
    /// The place of the animation in `animation-name`, 0 for a transition.
    pub(crate) position: usize,
    /// The styling pass that started the transition, 0 for an animation.
    pub(crate) generation: u64,
}
