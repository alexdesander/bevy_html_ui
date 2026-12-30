//! How easing functions are parsed and written.

use cssparser::{Parser, Token};

use super::{Easing, LinearStop, StepPosition};
use crate::{
    css::{
        parsing::{Fail, comma, nested},
        values::{finite, parse_comma_numbers, refuse_math, write_number, write_separated},
    },
    limits::{MAX_EASING_STEPS, MAX_LINEAR_STOPS},
};

impl Easing {
    /// Writes the easing function as `getComputedStyle` gives it.
    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            Easing::Linear => out.push_str("linear"),
            Easing::Ease => out.push_str("ease"),
            Easing::EaseIn => out.push_str("ease-in"),
            Easing::EaseOut => out.push_str("ease-out"),
            Easing::EaseInOut => out.push_str("ease-in-out"),
            &Easing::CubicBezier(x1, y1, x2, y2) => {
                out.push_str("cubic-bezier(");
                write_separated(out, ", ", &[x1, y1, x2, y2], |number, out| {
                    write_number(out, *number)
                });
                out.push(')');
            }
            Easing::Steps(count, position) => {
                out.push_str("steps(");
                out.push_str(&count.to_string());
                out.push_str(match position {
                    StepPosition::End => "",
                    StepPosition::Start => ", start",
                    StepPosition::JumpStart => ", jump-start",
                    StepPosition::JumpNone => ", jump-none",
                    StepPosition::JumpBoth => ", jump-both",
                });
                out.push(')');
            }
            Easing::LinearFunction(stops) => {
                out.push_str("linear(");
                write_separated(out, ", ", stops, |stop, out| {
                    write_number(out, stop.output);
                    out.push(' ');
                    write_number(out, finite(stop.input * 100.0));
                    out.push('%');
                });
                out.push(')');
            }
        }
    }
}

/// Parses an easing function: a keyword, `cubic-bezier()`, `steps()` or
/// `linear()`.
pub(in crate::css) fn parse_easing(input: &mut Parser) -> Result<Easing, Fail> {
    let name = match input.next()? {
        Token::Ident(ident) => {
            return Ok(cssparser::match_ignore_ascii_case! { ident,
                "linear" => Easing::Linear,
                "ease" => Easing::Ease,
                "ease-in" => Easing::EaseIn,
                "ease-out" => Easing::EaseOut,
                "ease-in-out" => Easing::EaseInOut,
                "step-start" => Easing::Steps(1, StepPosition::Start),
                "step-end" => Easing::Steps(1, StepPosition::End),
                _ => return Err(Fail::Invalid),
            });
        }
        Token::Function(name) => name.clone(),
        _ => return Err(Fail::Invalid),
    };
    cssparser::match_ignore_ascii_case! { &name,
        "cubic-bezier" => nested(input, cubic_bezier),
        "steps" => nested(input, steps),
        "linear" => nested(input, linear_function),
        _ => Err(Fail::Invalid),
    }
}

fn cubic_bezier(input: &mut Parser) -> Result<Easing, Fail> {
    let [x1, y1, x2, y2] = parse_comma_numbers(input)?;
    if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
        return Err(Fail::Invalid);
    }
    input.expect_exhausted()?;
    Ok(Easing::CubicBezier(x1, y1, x2, y2))
}

fn steps(input: &mut Parser) -> Result<Easing, Fail> {
    refuse_math(input, "on integers")?;
    let count = input.expect_integer()?;
    let position = if comma(input) {
        step_position(input)?
    } else {
        StepPosition::End
    };
    input.expect_exhausted()?;
    let least = match position {
        // Without a jump at either end, one step would have no jump at all.
        StepPosition::JumpNone => 2,
        _ => 1,
    };
    if count < least {
        return Err(Fail::Invalid);
    }
    if count as u32 > MAX_EASING_STEPS {
        return Err(Fail::Unsupported(format!(
            "`steps()` with more than {MAX_EASING_STEPS} steps"
        )));
    }
    Ok(Easing::Steps(count as u32, position))
}

fn step_position(input: &mut Parser) -> Result<StepPosition, Fail> {
    Ok(cssparser::match_ignore_ascii_case! { input.expect_ident()?,
        "jump-start" => StepPosition::JumpStart,
        "start" => StepPosition::Start,
        "jump-end" | "end" => StepPosition::End,
        "jump-none" => StepPosition::JumpNone,
        "jump-both" => StepPosition::JumpBoth,
        _ => return Err(Fail::Invalid),
    })
}

/// A point of `linear()` as the source writes it, where the input position may
/// be missing.
struct Point {
    output: f32,
    input: Option<f32>,
}

/// The arguments of `linear()`: at least two numbers, each with up to two
/// percentages before or after it. Two percentages make two points.
fn linear_function(input: &mut Parser) -> Result<Easing, Fail> {
    let mut points = Vec::new();
    let mut arguments = 0;
    loop {
        arguments += 1;
        let mut positions = Vec::new();
        input_positions(input, &mut positions);
        refuse_math(input, "on numbers")?;
        let output = finite(input.expect_number()?);
        if positions.is_empty() {
            input_positions(input, &mut positions);
        }
        if positions.is_empty() {
            points.push(Point {
                output,
                input: None,
            });
        }
        points.extend(positions.into_iter().map(|position| Point {
            output,
            input: Some(position),
        }));
        if points.len() > MAX_LINEAR_STOPS {
            return Err(Fail::Unsupported(format!(
                "`linear()` with more than {MAX_LINEAR_STOPS} points"
            )));
        }
        if input.is_exhausted() {
            break;
        }
        input.expect_comma()?;
    }
    // Chromium 158 also refuses a single number with two positions.
    if arguments < 2 {
        return Err(Fail::Invalid);
    }
    Ok(Easing::LinearFunction(complete(points).into()))
}

/// Adds the percentages that come next to `positions`, as fractions, until it
/// holds two.
fn input_positions(input: &mut Parser, positions: &mut Vec<f32>) {
    while positions.len() < 2 {
        match input.try_parse(|input| input.expect_percentage()) {
            Ok(fraction) => positions.push(finite(fraction)),
            Err(_) => break,
        }
    }
}

/// Fills in the missing input positions of `points`, which must not be empty,
/// as the CSS Easing standard says. The first defaults to 0 and the last to 1.
/// A position below an earlier one is raised to it. Those that are still
/// missing are spread evenly between their neighbors.
fn complete(mut points: Vec<Point>) -> Vec<LinearStop> {
    let last = points.len() - 1;
    points[0].input.get_or_insert(0.0);
    points[last].input.get_or_insert(1.0);
    let mut largest = f32::MIN;
    for position in points.iter_mut().filter_map(|point| point.input.as_mut()) {
        *position = position.max(largest);
        largest = *position;
    }
    let mut stops = Vec::with_capacity(points.len());
    // The last point so far that has a position.
    let mut start = 0;
    for (index, point) in points.iter().enumerate() {
        let Some(to) = point.input else { continue };
        let from = points[start].input.unwrap_or(0.0);
        let gap = (index - start) as f32;
        let between = points.get(start + 1..index).unwrap_or_default();
        for (offset, missing) in between.iter().enumerate() {
            stops.push(LinearStop {
                output: missing.output,
                input: from + (to - from) * (offset + 1) as f32 / gap,
            });
        }
        stops.push(LinearStop {
            output: point.output,
            input: to,
        });
        start = index;
    }
    stops
}
