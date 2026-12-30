//! Animations: `animation-name` and the other lists, the shorthand
//! `animation`, and the specs computed from the lists.

use std::sync::Arc;

use cssparser::{Parser, serialize_identifier, serialize_string};
use smol_str::SmolStr;

use super::{Direction, Easing, FillMode, PlayState, cycled, fill, parse_easing, parse_entries};
use crate::css::{
    parsing::{Fail, keyword, reserved_name},
    values::{Sign, parse_number, parse_time, write_number},
};

/// `animation-iteration-count`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Iterations {
    /// A number of iterations, not negative.
    Count(f32),
    /// `infinite`.
    Infinite,
}

impl Iterations {
    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            Iterations::Count(count) => write_number(out, *count),
            Iterations::Infinite => out.push_str("infinite"),
        }
    }
}

/// One animation that an element declares: an entry of `animation-name` with
/// the entries of the other `animation-*` lists at the same place. Lists that
/// are shorter start over.
#[derive(Clone, PartialEq, Debug)]
pub struct AnimationSpec {
    /// The name of its `@keyframes`. `None` stands for `none`.
    pub name: Option<SmolStr>,
    /// How long an iteration takes, in seconds.
    pub duration: f32,
    /// When it starts, in seconds. A negative delay skips the start of the
    /// animation.
    pub delay: f32,
    /// Its easing function, which applies within each interval between two
    /// keyframes.
    pub easing: Easing,
    /// How many times it runs.
    pub iterations: Iterations,
    /// Which way each iteration runs.
    pub direction: Direction,
    /// Whether its values apply before and after it runs.
    pub fill: FillMode,
    /// Whether it runs.
    pub play_state: PlayState,
}

/// The computed `animation-*` lists of an element.
pub(crate) struct AnimationListsRef<'a> {
    pub(crate) names: &'a [Option<SmolStr>],
    pub(crate) durations: &'a [f32],
    pub(crate) easings: &'a [Easing],
    pub(crate) delays: &'a [f32],
    pub(crate) iterations: &'a [Iterations],
    pub(crate) directions: &'a [Direction],
    pub(crate) fills: &'a [FillMode],
    pub(crate) play_states: &'a [PlayState],
}

/// The animations of the computed `animation-*` lists: one per entry of
/// `animation-name`. Entries that are `none` are included, so that the others
/// keep their places.
pub(crate) fn animations(lists: AnimationListsRef) -> Arc<[AnimationSpec]> {
    (0..lists.names.len())
        .map(|index| AnimationSpec {
            name: lists.names[index].clone(),
            duration: cycled(lists.durations, index, 0.0),
            delay: cycled(lists.delays, index, 0.0),
            easing: cycled(lists.easings, index, Easing::Ease),
            iterations: cycled(lists.iterations, index, Iterations::Count(1.0)),
            direction: cycled(lists.directions, index, Direction::Normal),
            fill: cycled(lists.fills, index, FillMode::None),
            play_state: cycled(lists.play_states, index, PlayState::Running),
        })
        .collect()
}

/// Parses an entry of `animation-name`: `none`, a name or a string. Chromium
/// 158 refuses an empty string.
pub(in crate::css) fn parse_animation_name(input: &mut Parser) -> Result<Option<SmolStr>, Fail> {
    if let Ok(name) = input.try_parse(|input| input.expect_string_cloned()) {
        if name.is_empty() {
            return Err(Fail::Invalid);
        }
        return Ok(Some(SmolStr::new(&*name)));
    }
    let ident = input.expect_ident()?;
    if reserved_name(ident) {
        return Err(Fail::Invalid);
    }
    if ident.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    Ok(Some(SmolStr::new(&**ident)))
}

/// Writes the name of an animation as `getComputedStyle` gives it: as an
/// identifier, or as a string if the identifier would be read as something
/// else.
pub(in crate::css) fn write_animation_name(out: &mut String, name: Option<&str>) {
    match name {
        None => out.push_str("none"),
        Some(name) if reserved_name(name) || name.eq_ignore_ascii_case("none") => {
            let _ = serialize_string(name, out);
        }
        Some(name) => {
            let _ = serialize_identifier(name, out);
        }
    }
}

/// Parses an entry of `animation-duration`: a time that is not negative, or
/// `auto`, which is 0 for the animations of CSS.
pub(in crate::css) fn parse_animation_duration(input: &mut Parser) -> Result<f32, Fail> {
    if keyword(input, "auto") {
        return Ok(0.0);
    }
    parse_time(input, Sign::NonNegative)
}

/// Parses an entry of `animation-iteration-count`.
pub(in crate::css) fn parse_iterations(input: &mut Parser) -> Result<Iterations, Fail> {
    if keyword(input, "infinite") {
        return Ok(Iterations::Infinite);
    }
    parse_number(input, Sign::NonNegative).map(Iterations::Count)
}

/// The lists that the `animation` shorthand sets.
#[derive(Default)]
pub(in crate::css) struct AnimationLists {
    pub(in crate::css) names: Vec<Option<SmolStr>>,
    pub(in crate::css) durations: Vec<f32>,
    pub(in crate::css) easings: Vec<Easing>,
    pub(in crate::css) delays: Vec<f32>,
    pub(in crate::css) iterations: Vec<Iterations>,
    pub(in crate::css) directions: Vec<Direction>,
    pub(in crate::css) fills: Vec<FillMode>,
    pub(in crate::css) play_states: Vec<PlayState>,
}

/// Parses the `animation` shorthand.
pub(in crate::css) fn parse_animation_shorthand(
    input: &mut Parser,
) -> Result<AnimationLists, Fail> {
    let entries = parse_entries(input, AnimationParts::parse)?;
    let mut lists = AnimationLists::default();
    for parts in entries {
        lists.names.push(parts.name.unwrap_or(None));
        lists.durations.push(parts.duration.unwrap_or(0.0));
        lists.easings.push(parts.easing.unwrap_or(Easing::Ease));
        lists.delays.push(parts.delay.unwrap_or(0.0));
        lists
            .iterations
            .push(parts.iterations.unwrap_or(Iterations::Count(1.0)));
        lists
            .directions
            .push(parts.direction.unwrap_or(Direction::Normal));
        lists.fills.push(parts.fill.unwrap_or(FillMode::None));
        lists
            .play_states
            .push(parts.play_state.unwrap_or(PlayState::Running));
    }
    Ok(lists)
}

/// The parts of one entry of the `animation` shorthand.
#[derive(Default)]
struct AnimationParts {
    name: Option<Option<SmolStr>>,
    duration: Option<f32>,
    delay: Option<f32>,
    easing: Option<Easing>,
    iterations: Option<Iterations>,
    direction: Option<Direction>,
    fill: Option<FillMode>,
    play_state: Option<PlayState>,
}

impl AnimationParts {
    /// Takes the parts in any order. At least one must be there. A keyword is
    /// the name only if it cannot be any other part that is still missing.
    fn parse(input: &mut Parser) -> Result<AnimationParts, Fail> {
        let mut parts = AnimationParts::default();
        let mut any = false;
        while fill(&mut parts.duration, input, parse_animation_duration)
            || fill(&mut parts.delay, input, |input| {
                parse_time(input, Sign::Any)
            })
            || fill(&mut parts.easing, input, parse_easing)
            || fill(&mut parts.iterations, input, parse_iterations)
            || fill(&mut parts.direction, input, Direction::parse)
            || fill(&mut parts.fill, input, FillMode::parse)
            || fill(&mut parts.play_state, input, PlayState::parse)
            || fill(&mut parts.name, input, parse_animation_name)
        {
            any = true;
        }
        if !any {
            return Err(Fail::Invalid);
        }
        Ok(parts)
    }
}
