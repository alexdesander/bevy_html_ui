//! Plain numbers, times and angles, and how numbers are written.

use std::fmt::Write;

use cssparser::{Parser, Token};

use super::{
    calc,
    length::{Accept, LengthPercentage},
};
use crate::css::parsing::{Fail, one_of, short};

/// A number: `flex-grow`, `flex-shrink`.
pub type Number = f32;

/// Which signs a number may have.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sign {
    Any,
    NonNegative,
}

impl Sign {
    /// `value`, unless its sign is not allowed.
    fn check(self, value: f32) -> Result<f32, Fail> {
        if value < 0.0 && self == Sign::NonNegative {
            return Err(Fail::Invalid);
        }
        Ok(value)
    }
}

/// `value` as a finite number: NaN becomes 0, and infinities become the
/// largest finite value, as CSS clamps values that are out of range.
pub(crate) fn finite(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(-f32::MAX, f32::MAX)
    }
}

/// A fraction as a percentage, which is finite.
pub(crate) fn percent(fraction: f32) -> f32 {
    finite((f64::from(fraction) * 100.0) as f32)
}

/// Parses a number.
pub(crate) fn parse_number(input: &mut Parser, sign: Sign) -> Result<f32, Fail> {
    refuse_math(input, "on numbers")?;
    sign.check(finite(input.expect_number()?))
}

/// Parses `N` numbers separated by commas.
pub(crate) fn parse_comma_numbers<const N: usize>(input: &mut Parser) -> Result<[f32; N], Fail> {
    let mut numbers = [0.0; N];
    for (index, number) in numbers.iter_mut().enumerate() {
        if index > 0 {
            input.expect_comma()?;
        }
        *number = parse_number(input, Sign::Any)?;
    }
    Ok(numbers)
}

/// Parses a number, or a percentage of one.
pub(crate) fn parse_factor(input: &mut Parser) -> Result<f32, Fail> {
    refuse_math(input, "on numbers")?;
    match *input.next()? {
        Token::Number { value, .. } => Ok(finite(value)),
        Token::Percentage { unit_value, .. } => Ok(finite(percent(unit_value) / 100.0)),
        _ => Err(Fail::Invalid),
    }
}

/// Parses a time in `s` or `ms` into seconds.
pub(crate) fn parse_time(input: &mut Parser, sign: Sign) -> Result<f32, Fail> {
    refuse_math(input, "on times")?;
    let (value, unit) = match input.next()? {
        Token::Dimension { value, unit, .. } => (f64::from(*value), unit.clone()),
        _ => return Err(Fail::Invalid),
    };
    let seconds = cssparser::match_ignore_ascii_case! { &unit,
        "s" => value,
        "ms" => value / 1000.0,
        _ => return Err(Fail::Invalid),
    };
    sign.check(finite(seconds as f32))
}

/// The largest angle Chromium computes, in degrees.
const MAX_ANGLE: f32 = 2_867_080_569_122_160.0;

/// Parses an angle into degrees. A zero needs no unit.
pub(super) fn parse_angle(input: &mut Parser) -> Result<f32, Fail> {
    refuse_math(input, "on angles")?;
    match *input.next()? {
        Token::Number { value: 0.0, .. } => Ok(0.0),
        Token::Dimension {
            value, ref unit, ..
        } => parse_angle_unit(value, unit)
            .map(|degrees| degrees.clamp(-MAX_ANGLE, MAX_ANGLE))
            .ok_or(Fail::Invalid),
        _ => Err(Fail::Invalid),
    }
}

/// `value` in the angle unit `unit`, in degrees. `None` if `unit` is no angle
/// unit.
pub(crate) fn parse_angle_unit(value: f32, unit: &str) -> Option<f32> {
    let per_unit = cssparser::match_ignore_ascii_case! { unit,
        "deg" => 1.0,
        "grad" => 0.9,
        "rad" => 180.0 / std::f32::consts::PI,
        "turn" => 360.0,
        _ => return None,
    };
    Some(finite(value * per_unit))
}

/// The math functions of CSS besides `calc()`, none of which is supported.
pub(super) const MATH_FUNCTIONS: &[&str] = &[
    "min",
    "max",
    "clamp",
    "round",
    "mod",
    "rem",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "atan2",
    "pow",
    "sqrt",
    "hypot",
    "log",
    "exp",
    "abs",
    "sign",
    "calc-size",
    "env",
    "attr",
];

/// Fails if a math function comes next where a plain number, time or angle is
/// expected.
///
/// Math is supported on lengths only, so elsewhere it is not supported.
/// `context` ends the message, as "on numbers". A `calc()` of lengths or
/// percentages, however, is invalid there. This way a shorthand can still try
/// it as one of its lengths.
pub(crate) fn refuse_math(input: &mut Parser, context: &str) -> Result<(), Fail> {
    refuse_math_unless(input, context, |_| false)
}

/// [`refuse_math`] where a percentage is valid: a `calc()` of percentages is
/// not supported there, rather than invalid.
pub(crate) fn refuse_math_but_percentages(input: &mut Parser, context: &str) -> Result<(), Fail> {
    refuse_math_unless(input, context, |value| {
        matches!(value, LengthPercentage::Percentage(_))
    })
}

fn refuse_math_unless(
    input: &mut Parser,
    context: &str,
    valid: fn(&LengthPercentage) -> bool,
) -> Result<(), Fail> {
    let state = input.state();
    let name = match input.next() {
        Ok(Token::Function(name)) => name.clone(),
        _ => {
            input.reset(&state);
            return Ok(());
        }
    };
    let is_calc = name.eq_ignore_ascii_case("calc");
    let length = if is_calc {
        calc::parse(input, Accept::ANY).ok()
    } else {
        None
    };
    input.reset(&state);
    if length.is_some_and(|length| !valid(&length)) {
        return Err(Fail::Invalid);
    }
    if is_calc || one_of(&name, MATH_FUNCTIONS) {
        return Err(Fail::Unsupported(format!("`{}()` {context}", short(&name))));
    }
    Ok(())
}

/// Writes `value` as Chromium prints numbers: with at most six significant
/// digits, and in exponent form outside of 1e-5 to 1e6. This is `%g` of C.
pub(crate) fn write_number(out: &mut String, value: f32) {
    if value == 0.0 || !value.is_finite() {
        // -0 prints as 0. NaN and infinities never get into a value.
        out.push('0');
        return;
    }
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if (-4..6).contains(&exponent) {
        let fixed = format!("{value:.*}", (5 - exponent) as usize);
        out.push_str(trim_zeros(&fixed));
    } else {
        let sign = if exponent < 0 { '-' } else { '+' };
        let _ = write!(
            out,
            "{}e{sign}{:02}",
            trim_zeros(mantissa),
            exponent.unsigned_abs()
        );
    }
}

/// `number` without trailing zeros after its decimal point.
fn trim_zeros(number: &str) -> &str {
    if number.contains('.') {
        number.trim_end_matches('0').trim_end_matches('.')
    } else {
        number
    }
}

/// Writes `values` with `write`, with `separator` between them.
pub(crate) fn write_separated<T>(
    out: &mut String,
    separator: &str,
    values: &[T],
    write: impl Fn(&T, &mut String),
) {
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push_str(separator);
        }
        write(value, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_chromium_prints_them() {
        let cases: &[(f32, &str)] = &[
            (0.0, "0"),
            (-0.0, "0"),
            (12.0, "12"),
            (0.1, "0.1"),
            (1.234_567_9, "1.23457"),
            (33.333_332, "33.3333"),
            (450.5, "450.5"),
            (-2.5, "-2.5"),
            (123_456_790.0, "1.23457e+08"),
            (100_000_000.0, "1e+08"),
            (30_000_000.0, "3e+07"),
            (1e-7, "1e-07"),
            (f32::MAX, "3.40282e+38"),
            (1e30, "1e+30"),
            (999_999.5, "1e+06"),
            (0.0001, "0.0001"),
        ];
        for &(value, expected) in cases {
            let mut out = String::new();
            write_number(&mut out, value);
            assert_eq!(out, expected, "{value:e}");
        }
    }
}
