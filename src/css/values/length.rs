//! Lengths and percentages.

use std::sync::Arc;

use cssparser::{Parser, Token};

use super::{
    calc::{self, CalcNode},
    number::{MATH_FUNCTIONS, finite, percent, write_number},
};
use crate::css::parsing::{Fail, keyword, keyword_or, one_of, short};

/// A length in one of the supported units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Length {
    /// CSS pixels.
    Px(f32),
    /// Times the element's font size (the parent's, on `font-size` itself).
    Em(f32),
    /// Times the root element's font size.
    Rem(f32),
    /// Percent of the viewport's width.
    Vw(f32),
    /// Percent of the viewport's height.
    Vh(f32),
    /// Percent of the viewport's smaller side.
    Vmin(f32),
    /// Percent of the viewport's larger side.
    Vmax(f32),
}

/// A length, a percentage or a `calc()` that mixes them.
#[derive(Clone, PartialEq, Debug)]
pub enum LengthPercentage {
    /// A length.
    Length(Length),
    /// A fraction of the reference size: `50%` is `0.5`.
    Percentage(f32),
    /// A `calc()` with more than one unit left after simplification.
    Calc(Arc<CalcNode>),
}

/// `auto`, or a length or percentage.
#[derive(Clone, PartialEq, Debug)]
pub enum LengthPercentageAuto {
    /// `auto`.
    Auto,
    /// A length or percentage.
    LengthPercentage(LengthPercentage),
}

/// `none`, or a length or percentage: `max-width` and `max-height`.
#[derive(Clone, PartialEq, Debug)]
pub enum LengthPercentageNone {
    /// `none`.
    None,
    /// A length or percentage.
    LengthPercentage(LengthPercentage),
}

impl Length {
    /// The number before the unit.
    pub fn value(self) -> f32 {
        match self {
            Length::Px(value)
            | Length::Em(value)
            | Length::Rem(value)
            | Length::Vw(value)
            | Length::Vh(value)
            | Length::Vmin(value)
            | Length::Vmax(value) => value,
        }
    }

    /// The unit as CSS writes it.
    pub fn unit(self) -> &'static str {
        match self {
            Length::Px(_) => "px",
            Length::Em(_) => "em",
            Length::Rem(_) => "rem",
            Length::Vw(_) => "vw",
            Length::Vh(_) => "vh",
            Length::Vmin(_) => "vmin",
            Length::Vmax(_) => "vmax",
        }
    }

    pub(crate) fn write_css(self, out: &mut String) {
        write_number(out, self.value());
        out.push_str(self.unit());
    }
}

impl LengthPercentage {
    /// Zero pixels.
    pub const ZERO: LengthPercentage = LengthPercentage::Length(Length::Px(0.0));
    /// `0%`.
    pub(crate) const ZERO_PERCENT: LengthPercentage = LengthPercentage::Percentage(0.0);

    pub(crate) const fn px(value: f32) -> LengthPercentage {
        LengthPercentage::Length(Length::Px(value))
    }

    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            LengthPercentage::Length(length) => length.write_css(out),
            LengthPercentage::Percentage(fraction) => {
                write_number(out, percent(*fraction));
                out.push('%');
            }
            LengthPercentage::Calc(calc) => calc.write_css(out),
        }
    }
}

impl LengthPercentageAuto {
    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            LengthPercentageAuto::Auto => out.push_str("auto"),
            LengthPercentageAuto::LengthPercentage(value) => value.write_css(out),
        }
    }
}

/// Which values a property accepts where it takes a length.
#[derive(Clone, Copy)]
pub(crate) struct Accept {
    /// Whether a percentage is valid too.
    pub(crate) percentage: bool,
    /// Whether the value may be negative.
    pub(crate) negative: bool,
    /// Whether a plain number is valid too. If so, a `calc()` of numbers is
    /// valid CSS that is not supported, rather than invalid.
    pub(crate) number: bool,
}

impl Accept {
    pub(crate) const ANY: Accept = Accept {
        percentage: true,
        negative: true,
        number: false,
    };
    pub(crate) const NON_NEGATIVE: Accept = Accept {
        percentage: true,
        negative: false,
        number: false,
    };
    pub(crate) const NON_NEGATIVE_LENGTH: Accept = Accept {
        percentage: false,
        negative: false,
        number: false,
    };
}

/// Parses a length, a percentage (if accepted), a unitless zero or a
/// `calc()`.
pub(crate) fn parse_length_percentage(
    input: &mut Parser,
    accept: Accept,
) -> Result<LengthPercentage, Fail> {
    let token = input.next()?.clone();
    let value = match token {
        Token::Dimension {
            value, ref unit, ..
        } => {
            let length = length(value, unit)?;
            if length.value() < 0.0 && !accept.negative {
                return Err(Fail::Invalid);
            }
            LengthPercentage::Length(length)
        }
        Token::Percentage { unit_value, .. } if accept.percentage => {
            let value = finite(unit_value);
            if value < 0.0 && !accept.negative {
                return Err(Fail::Invalid);
            }
            LengthPercentage::Percentage(value)
        }
        Token::Number { value: 0.0, .. } => LengthPercentage::Length(Length::Px(0.0)),
        Token::Function(ref name) if name.eq_ignore_ascii_case("calc") => {
            return calc::parse(input, accept);
        }
        Token::Function(ref name) if one_of(name, MATH_FUNCTIONS) => {
            return Err(Fail::unsupported_function(name));
        }
        _ => return Err(Fail::Invalid),
    };
    Ok(value)
}

/// Parses `auto`, or what [`parse_length_percentage`] takes. The
/// `unsupported` keywords are refused as not supported.
pub(crate) fn parse_length_percentage_auto(
    input: &mut Parser,
    accept: Accept,
    unsupported: &[&str],
) -> Result<LengthPercentageAuto, Fail> {
    if keyword(input, "auto") {
        return Ok(LengthPercentageAuto::Auto);
    }
    keyword_or(input, unsupported, |input| {
        parse_length_percentage(input, accept)
    })
    .map(LengthPercentageAuto::LengthPercentage)
}

/// The length of a dimension token, or why its unit is refused.
pub(super) fn length(value: f32, unit: &str) -> Result<Length, Fail> {
    const UNSUPPORTED: &[&str] = &[
        "cm", "mm", "q", "in", "pt", "pc", "ex", "ch", "cap", "ic", "lh", "rlh", "rex", "rch",
        "rcap", "ric", "vi", "vb", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "svi", "svb", "lvi",
        "lvb", "dvi", "dvb", "svmin", "svmax", "lvmin", "lvmax", "dvmin", "dvmax", "cqw", "cqh",
        "cqi", "cqb", "cqmin", "cqmax",
    ];
    let value = finite(value);
    let make: Option<fn(f32) -> Length> = cssparser::match_ignore_ascii_case! { unit,
        "px" => Some(Length::Px),
        "em" => Some(Length::Em),
        "rem" => Some(Length::Rem),
        "vw" => Some(Length::Vw),
        "vh" => Some(Length::Vh),
        "vmin" => Some(Length::Vmin),
        "vmax" => Some(Length::Vmax),
        _ => None,
    };
    if let Some(make) = make {
        return Ok(make(value));
    }
    if one_of(unit, UNSUPPORTED) {
        return Err(Fail::Unsupported(format!("the unit `{}`", short(unit))));
    }
    Err(Fail::Invalid)
}
