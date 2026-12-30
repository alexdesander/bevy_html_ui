//! Transitions: `transition-property`, the shorthand `transition`, and the
//! specs computed from the lists.

use std::sync::Arc;

use cssparser::{Parser, serialize_identifier};
use smol_str::SmolStr;

use super::{Easing, TransitionBehavior, cycled, fill, parse_easing, parse_entries, parse_list};
use crate::css::{
    PropertyId, Shorthand,
    parsing::{Fail, reserved_name},
    properties::unsupported,
    values::{Sign, parse_time},
};

/// An entry of `transition-property`.
#[derive(Clone, PartialEq, Debug)]
pub enum TransitionProperty {
    /// `none`, which is only valid as the only entry.
    None,
    /// `all`.
    All,
    /// A longhand, or a custom property.
    Longhand(PropertyId),
    /// A shorthand, which stands for its longhands.
    Shorthand(Shorthand),
    /// A name that is unknown or not supported. It is kept, as the standard
    /// says, but transitions nothing. A known name is in lowercase.
    Other(SmolStr),
}

impl TransitionProperty {
    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            TransitionProperty::None => out.push_str("none"),
            TransitionProperty::All => out.push_str("all"),
            TransitionProperty::Longhand(property) => {
                // Writing to a string cannot fail.
                let _ = serialize_identifier(property.name(), out);
            }
            TransitionProperty::Shorthand(shorthand) => out.push_str(shorthand.name()),
            TransitionProperty::Other(name) => {
                let _ = serialize_identifier(name, out);
            }
        }
    }
}

/// Parses `transition-property`. `none` is only valid alone.
pub(in crate::css) fn parse_transition_properties(
    input: &mut Parser,
) -> Result<Arc<[TransitionProperty]>, Fail> {
    let list = parse_list(input, transition_property)?;
    if list.len() > 1 && list.contains(&TransitionProperty::None) {
        return Err(Fail::Invalid);
    }
    Ok(list)
}

/// An entry of `transition-property`.
fn transition_property(input: &mut Parser) -> Result<TransitionProperty, Fail> {
    let ident = input.expect_ident()?;
    if reserved_name(ident) {
        return Err(Fail::Invalid);
    }
    Ok(if ident.eq_ignore_ascii_case("none") {
        TransitionProperty::None
    } else if ident.eq_ignore_ascii_case("all") {
        TransitionProperty::All
    } else if let Some(shorthand) = Shorthand::from_name(ident) {
        TransitionProperty::Shorthand(shorthand)
    } else if let Some(property) = PropertyId::from_name(ident) {
        TransitionProperty::Longhand(property)
    } else if unsupported(ident) {
        TransitionProperty::Other(ident.to_ascii_lowercase().into())
    } else {
        TransitionProperty::Other(SmolStr::new(&**ident))
    })
}

/// One transition that an element declares: an entry of `transition-property`
/// with the entries of the other `transition-*` lists at the same place. Lists
/// that are shorter start over.
#[derive(Clone, PartialEq, Debug)]
pub struct TransitionSpec {
    /// What it transitions.
    pub property: TransitionProperty,
    /// How long it takes, in seconds.
    pub duration: f32,
    /// How long after the change it starts, in seconds. A negative delay skips
    /// the start of the transition.
    pub delay: f32,
    /// Its easing function.
    pub easing: Easing,
    /// Whether discrete properties transition.
    pub behavior: TransitionBehavior,
}

/// The transitions of the computed `transition-*` lists: one per entry of
/// `transition-property`, without those that are `none`.
pub(crate) fn transitions(
    properties: &[TransitionProperty],
    durations: &[f32],
    easings: &[Easing],
    delays: &[f32],
    behaviors: &[TransitionBehavior],
) -> Arc<[TransitionSpec]> {
    properties
        .iter()
        .enumerate()
        .filter(|(_, property)| **property != TransitionProperty::None)
        .map(|(index, property)| TransitionSpec {
            property: property.clone(),
            duration: cycled(durations, index, 0.0),
            delay: cycled(delays, index, 0.0),
            easing: cycled(easings, index, Easing::Ease),
            behavior: cycled(behaviors, index, TransitionBehavior::Normal),
        })
        .collect()
}

/// The lists that the `transition` shorthand sets.
#[derive(Default)]
pub(in crate::css) struct TransitionLists {
    pub(in crate::css) properties: Vec<TransitionProperty>,
    pub(in crate::css) durations: Vec<f32>,
    pub(in crate::css) easings: Vec<Easing>,
    pub(in crate::css) delays: Vec<f32>,
    pub(in crate::css) behaviors: Vec<TransitionBehavior>,
}

/// Parses the `transition` shorthand.
pub(in crate::css) fn parse_transition_shorthand(
    input: &mut Parser,
) -> Result<TransitionLists, Fail> {
    let entries = parse_entries(input, TransitionParts::parse)?;
    let several = entries.len() > 1;
    let mut lists = TransitionLists::default();
    for parts in entries {
        let property = parts.property.unwrap_or(TransitionProperty::All);
        if several && property == TransitionProperty::None {
            return Err(Fail::Invalid);
        }
        lists.properties.push(property);
        lists.durations.push(parts.duration.unwrap_or(0.0));
        lists.easings.push(parts.easing.unwrap_or(Easing::Ease));
        lists.delays.push(parts.delay.unwrap_or(0.0));
        lists
            .behaviors
            .push(parts.behavior.unwrap_or(TransitionBehavior::Normal));
    }
    Ok(lists)
}

/// The parts of one entry of the `transition` shorthand.
#[derive(Default)]
struct TransitionParts {
    property: Option<TransitionProperty>,
    duration: Option<f32>,
    delay: Option<f32>,
    easing: Option<Easing>,
    behavior: Option<TransitionBehavior>,
}

impl TransitionParts {
    /// Takes the parts in any order. At least one must be there. A keyword is
    /// an easing function or a behavior if it can be, and otherwise a
    /// property.
    fn parse(input: &mut Parser) -> Result<TransitionParts, Fail> {
        let mut parts = TransitionParts::default();
        let mut any = false;
        while parts.take_time(input)?
            || fill(&mut parts.easing, input, parse_easing)
            || fill(&mut parts.behavior, input, TransitionBehavior::parse)
            || fill(&mut parts.property, input, transition_property)
        {
            any = true;
        }
        if !any {
            return Err(Fail::Invalid);
        }
        Ok(parts)
    }

    /// Takes a time if one comes next and is still missing. The first one that
    /// is not negative is the duration, and the other one the delay.
    fn take_time(&mut self, input: &mut Parser) -> Result<bool, Fail> {
        if self.duration.is_some() && self.delay.is_some() {
            return Ok(false);
        }
        let Ok(seconds) = input.try_parse(|input| parse_time(input, Sign::Any)) else {
            return Ok(false);
        };
        if self.duration.is_none() && seconds >= 0.0 {
            self.duration = Some(seconds);
        } else if self.delay.is_none() {
            self.delay = Some(seconds);
        } else {
            return Err(Fail::Invalid);
        }
        Ok(true)
    }
}
