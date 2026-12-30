//! The values of transitions and animations: easing functions, the lists of the
//! `transition-*` and `animation-*` properties, and the specs that an element
//! computes from these lists, one per transitioned property or animation.

mod animation;
mod easing;
#[cfg(test)]
mod tests;
mod transition;

use std::sync::Arc;

use cssparser::Parser;

pub use super::values::{Direction, FillMode, PlayState, ScrollBehavior, TransitionBehavior};
pub use {
    animation::{AnimationSpec, Iterations},
    easing::{Easing, LinearStop, StepPosition},
    transition::{TransitionProperty, TransitionSpec},
};

pub(crate) use {
    animation::{AnimationListsRef, animations},
    transition::transitions,
};

// What the properties and the shorthands take from here.
pub(super) use {
    animation::{
        parse_animation_duration, parse_animation_name, parse_animation_shorthand,
        parse_iterations, write_animation_name,
    },
    easing::parse_easing,
    transition::{parse_transition_properties, parse_transition_shorthand},
};

use super::{
    PropertyId,
    parsing::{Fail, comma_list},
};
use crate::limits::MAX_MOTION_LIST;

/// Whether keyframes and transitions animate `property`. As in Chromium, these
/// are all properties but those of transitions and animations themselves.
pub(crate) fn animatable(property: &PropertyId) -> bool {
    let name = property.name();
    !name.starts_with("transition-") && !name.starts_with("animation-")
}

/// Parses a list of at most [`MAX_MOTION_LIST`] values that `parse` takes.
pub(super) fn parse_list<T>(
    input: &mut Parser,
    parse: impl Fn(&mut Parser) -> Result<T, Fail>,
) -> Result<Arc<[T]>, Fail> {
    parse_entries(input, parse).map(Into::into)
}

/// Parses the entries of a list or of a shorthand.
fn parse_entries<T>(
    input: &mut Parser,
    parse: impl Fn(&mut Parser) -> Result<T, Fail>,
) -> Result<Vec<T>, Fail> {
    comma_list(input, MAX_MOTION_LIST, "entries", parse)
}

/// Fills an empty `slot` with a value that `parse` takes, and returns whether
/// it did. A value that is not supported counts as none, because it may still
/// be another part of a shorthand.
fn fill<T>(
    slot: &mut Option<T>,
    input: &mut Parser,
    parse: impl FnOnce(&mut Parser) -> Result<T, Fail>,
) -> bool {
    if slot.is_some() {
        return false;
    }
    *slot = input.try_parse(parse).ok();
    slot.is_some()
}

/// The entry at `index` of a list that starts over as often as needed. An
/// empty list, which no declaration gives, has `default`.
fn cycled<T: Clone>(list: &[T], index: usize, default: T) -> T {
    match list.len() {
        0 => default,
        length => list[index % length].clone(),
    }
}
