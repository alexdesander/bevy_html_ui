//! The lists of the `transition-*` and `animation-*` properties.

use PropertyValue as V;
use cssparser::Parser;

use super::Parsed;
use crate::css::{
    motion::{
        Direction, FillMode, PlayState, TransitionBehavior, parse_animation_duration,
        parse_animation_name, parse_easing, parse_iterations, parse_list,
        parse_transition_properties,
    },
    properties::PropertyValue,
    values::{Sign, parse_time},
};

pub(in crate::css::properties) fn transition_property(input: &mut Parser) -> Parsed {
    parse_transition_properties(input).map(V::TransitionProperties)
}

pub(in crate::css::properties) fn transition_duration(input: &mut Parser) -> Parsed {
    parse_list(input, |input| parse_time(input, Sign::NonNegative)).map(V::Times)
}

/// `transition-delay` and `animation-delay`.
pub(in crate::css::properties) fn delays(input: &mut Parser) -> Parsed {
    parse_list(input, |input| parse_time(input, Sign::Any)).map(V::Times)
}

/// `transition-timing-function` and `animation-timing-function`.
pub(in crate::css::properties) fn easings(input: &mut Parser) -> Parsed {
    parse_list(input, parse_easing).map(V::Easings)
}

pub(in crate::css::properties) fn transition_behavior(input: &mut Parser) -> Parsed {
    parse_list(input, TransitionBehavior::parse).map(V::TransitionBehaviors)
}

pub(in crate::css::properties) fn animation_name(input: &mut Parser) -> Parsed {
    parse_list(input, parse_animation_name).map(V::AnimationNames)
}

pub(in crate::css::properties) fn animation_duration(input: &mut Parser) -> Parsed {
    parse_list(input, parse_animation_duration).map(V::Times)
}

pub(in crate::css::properties) fn animation_iteration_count(input: &mut Parser) -> Parsed {
    parse_list(input, parse_iterations).map(V::Iterations)
}

pub(in crate::css::properties) fn animation_direction(input: &mut Parser) -> Parsed {
    parse_list(input, Direction::parse).map(V::Directions)
}

pub(in crate::css::properties) fn animation_fill_mode(input: &mut Parser) -> Parsed {
    parse_list(input, FillMode::parse).map(V::FillModes)
}

pub(in crate::css::properties) fn animation_play_state(input: &mut Parser) -> Parsed {
    parse_list(input, PlayState::parse).map(V::PlayStates)
}
