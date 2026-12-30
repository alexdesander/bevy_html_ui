//! `transition` and `animation`.

use cssparser::Parser;

use crate::css::{
    motion::{parse_animation_shorthand, parse_transition_shorthand},
    parsing::Fail,
    properties::PropertyValue,
};

pub(super) fn transition(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let lists = parse_transition_shorthand(input)?;
    Ok(vec![
        PropertyValue::TransitionProperties(lists.properties.into()),
        PropertyValue::Times(lists.durations.into()),
        PropertyValue::Easings(lists.easings.into()),
        PropertyValue::Times(lists.delays.into()),
        PropertyValue::TransitionBehaviors(lists.behaviors.into()),
    ])
}

pub(super) fn animation(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let lists = parse_animation_shorthand(input)?;
    Ok(vec![
        PropertyValue::AnimationNames(lists.names.into()),
        PropertyValue::Times(lists.durations.into()),
        PropertyValue::Easings(lists.easings.into()),
        PropertyValue::Times(lists.delays.into()),
        PropertyValue::Iterations(lists.iterations.into()),
        PropertyValue::Directions(lists.directions.into()),
        PropertyValue::FillModes(lists.fills.into()),
        PropertyValue::PlayStates(lists.play_states.into()),
    ])
}
