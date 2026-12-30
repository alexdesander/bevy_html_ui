//! `calc()` on lengths and percentages.
//!
//! Multiplication and division need a plain number on one side, so every
//! valid `calc()` of lengths and percentages equals a sum with one coefficient
//! per unit. Parsing simplifies it to that sum.

use std::sync::Arc;

use cssparser::{Parser, Token};

use super::{
    length::{Accept, Length, LengthPercentage, length},
    number::{finite, percent, write_number},
};
use crate::{
    css::parsing::{Fail, nested},
    limits::MAX_CALC_DEPTH,
};

/// A `calc()` simplified to a sum with one term per unit.
///
/// A term of zero is missing. The fields are in the order in which CSS writes
/// the terms: percentage first, then the units alphabetically.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct CalcNode {
    /// A fraction of the reference size: `50%` is `0.5`.
    pub percentage: f32,
    /// Font sizes of the element, or of its parent in `font-size`.
    pub em: f32,
    /// CSS pixels.
    pub px: f32,
    /// Font sizes of the root element.
    pub rem: f32,
    /// Hundredths of the viewport's height.
    pub vh: f32,
    /// Hundredths of the viewport's larger side.
    pub vmax: f32,
    /// Hundredths of the viewport's smaller side.
    pub vmin: f32,
    /// Hundredths of the viewport's width.
    pub vw: f32,
}

/// The terms of a sum, in the order of [`CalcNode`]'s fields.
type Terms<T> = [T; 8];

/// The index of the percentage in [`Terms`].
const PERCENTAGE: usize = 0;

/// The units of the terms after the percentage.
const UNITS: [fn(f32) -> Length; 7] = [
    Length::Em,
    Length::Px,
    Length::Rem,
    Length::Vh,
    Length::Vmax,
    Length::Vmin,
    Length::Vw,
];

/// The index of a length in [`Terms`].
fn index(length: Length) -> usize {
    match length {
        Length::Em(_) => 1,
        Length::Px(_) => 2,
        Length::Rem(_) => 3,
        Length::Vh(_) => 4,
        Length::Vmax(_) => 5,
        Length::Vmin(_) => 6,
        Length::Vw(_) => 7,
    }
}

/// The value of a sum whose only term is `value`, at `index` in [`Terms`].
fn single_term(index: usize, value: f32) -> LengthPercentage {
    match index {
        PERCENTAGE => LengthPercentage::Percentage(value),
        _ => LengthPercentage::Length(UNITS[index - 1](value)),
    }
}

/// The value of a subexpression.
#[derive(Clone, Copy)]
enum Value {
    Number(f64),
    /// A sum of lengths and percentages.
    Sum(Terms<f64>),
}

/// Parses the arguments of a `calc()` whose function token `input` just
/// returned.
pub(super) fn parse(input: &mut Parser, accept: Accept) -> Result<LengthPercentage, Fail> {
    let terms = match nested(input, |input| sum(input, accept, 1))? {
        Value::Sum(terms) => terms,
        Value::Number(_) if accept.number => {
            return Err(Fail::Unsupported("`calc()` on numbers".to_owned()));
        }
        Value::Number(_) => return Err(Fail::Invalid),
    };
    Ok(simplified(
        terms.map(|term| finite(term as f32)),
        accept.negative,
    ))
}

/// The sum of `terms`: a [`CalcNode`] only if there are several.
fn simplified(terms: Terms<f32>, negative: bool) -> LengthPercentage {
    let present: Vec<usize> = (0..terms.len()).filter(|&i| terms[i] != 0.0).collect();
    match present[..] {
        [] => LengthPercentage::ZERO,
        [index] => {
            // Clamping a lone term at parse time equals clamping the result.
            let value = terms[index];
            single_term(index, if negative { value } else { value.max(0.0) })
        }
        _ => LengthPercentage::Calc(Arc::new(CalcNode::from_terms(terms))),
    }
}

/// `calc(100% - value)`.
pub(super) fn from_end(value: &LengthPercentage) -> LengthPercentage {
    let mut terms = match value {
        LengthPercentage::Calc(calc) => calc.terms(),
        LengthPercentage::Percentage(fraction) => {
            let mut terms = Terms::default();
            terms[PERCENTAGE] = *fraction;
            terms
        }
        LengthPercentage::Length(length) => {
            let mut terms = Terms::default();
            terms[index(*length)] = length.value();
            terms
        }
    }
    .map(|term: f32| -term);
    terms[PERCENTAGE] = finite(terms[PERCENTAGE] + 1.0);
    if terms.iter().all(|term| *term == 0.0) {
        return LengthPercentage::ZERO_PERCENT;
    }
    simplified(terms, true)
}

/// Parses `product [ ('+' | '-') product ]*`.
fn sum(input: &mut Parser, accept: Accept, depth: usize) -> Result<Value, Fail> {
    let mut total = product(input, accept, depth)?;
    loop {
        let state = input.state();
        let Some(sign) = sum_operator(input) else {
            input.reset(&state);
            return Ok(total);
        };
        let right = product(input, accept, depth)?;
        total = match (total, right) {
            (Value::Number(a), Value::Number(b)) => Value::Number(a + sign * b),
            (Value::Sum(mut a), Value::Sum(b)) => {
                for (a, b) in a.iter_mut().zip(b) {
                    *a += sign * b;
                }
                Value::Sum(a)
            }
            _ => return Err(Fail::Invalid),
        };
    }
}

/// Takes `+` or `-` between whitespace, and returns the sign of the operand
/// after it.
fn sum_operator(input: &mut Parser) -> Option<f64> {
    let Ok(Token::WhiteSpace(_)) = input.next_including_whitespace() else {
        return None;
    };
    let sign = match input.next() {
        Ok(Token::Delim('+')) => 1.0,
        Ok(Token::Delim('-')) => -1.0,
        _ => return None,
    };
    let Ok(Token::WhiteSpace(_)) = input.next_including_whitespace() else {
        return None;
    };
    Some(sign)
}

/// Parses `value [ ('*' | '/') value ]*`. One side of `*` and the right side
/// of `/` must be numbers.
fn product(input: &mut Parser, accept: Accept, depth: usize) -> Result<Value, Fail> {
    let mut total = value(input, accept, depth)?;
    loop {
        let state = input.state();
        let divide = match input.next() {
            Ok(Token::Delim('*')) => false,
            Ok(Token::Delim('/')) => true,
            _ => {
                input.reset(&state);
                return Ok(total);
            }
        };
        let right = value(input, accept, depth)?;
        total = match (total, right, divide) {
            (Value::Number(a), Value::Number(b), false) => Value::Number(a * b),
            (Value::Number(a), Value::Number(b), true) => Value::Number(a / b),
            (Value::Sum(a), Value::Number(b), false) | (Value::Number(b), Value::Sum(a), false) => {
                Value::Sum(a.map(|term| term * b))
            }
            (Value::Sum(a), Value::Number(b), true) => Value::Sum(a.map(|term| term / b)),
            _ => return Err(Fail::Invalid),
        };
    }
}

/// Parses a number, a length, a percentage, a constant, or a nested `calc()`
/// or sum in parentheses.
fn value(input: &mut Parser, accept: Accept, depth: usize) -> Result<Value, Fail> {
    let token = input.next()?.clone();
    let mut terms = Terms::<f64>::default();
    match token {
        Token::Number { value, .. } => return Ok(Value::Number(value.into())),
        Token::Dimension {
            value, ref unit, ..
        } => {
            let length = length(value, unit)?;
            terms[index(length)] = length.value().into();
        }
        Token::Percentage { unit_value, .. } if accept.percentage => {
            terms[PERCENTAGE] = unit_value.into();
        }
        Token::ParenthesisBlock => return block(input, accept, depth),
        Token::Function(ref name) if name.eq_ignore_ascii_case("calc") => {
            return block(input, accept, depth);
        }
        Token::Ident(ref name) => {
            let constant = match () {
                () if name.eq_ignore_ascii_case("e") => std::f64::consts::E,
                () if name.eq_ignore_ascii_case("pi") => std::f64::consts::PI,
                () if name.eq_ignore_ascii_case("infinity") => f64::INFINITY,
                () if name.eq_ignore_ascii_case("-infinity") => f64::NEG_INFINITY,
                () if name.eq_ignore_ascii_case("nan") => f64::NAN,
                () => return Err(Fail::Invalid),
            };
            return Ok(Value::Number(constant));
        }
        _ => return Err(Fail::Invalid),
    }
    Ok(Value::Sum(terms))
}

/// Parses the sum inside a nested `calc()` or parentheses, within the depth
/// limit.
fn block(input: &mut Parser, accept: Accept, depth: usize) -> Result<Value, Fail> {
    if depth >= MAX_CALC_DEPTH {
        return Err(Fail::Invalid);
    }
    nested(input, |input| sum(input, accept, depth + 1))
}

impl CalcNode {
    fn terms(&self) -> Terms<f32> {
        [
            self.percentage,
            self.em,
            self.px,
            self.rem,
            self.vh,
            self.vmax,
            self.vmin,
            self.vw,
        ]
    }

    fn from_terms(terms: Terms<f32>) -> CalcNode {
        let [percentage, em, px, rem, vh, vmax, vmin, vw] = terms;
        CalcNode {
            percentage,
            em,
            px,
            rem,
            vh,
            vmax,
            vmin,
            vw,
        }
    }

    pub(crate) fn write_css(&self, out: &mut String) {
        out.push_str("calc(");
        let mut first = true;
        for (index, term) in self.terms().into_iter().enumerate() {
            if term == 0.0 {
                continue;
            }
            let (shown, unit) = match index {
                PERCENTAGE => (percent(term), "%"),
                _ => (term, UNITS[index - 1](term).unit()),
            };
            if first {
                write_number(out, shown);
            } else {
                out.push_str(if shown < 0.0 { " - " } else { " + " });
                write_number(out, shown.abs());
            }
            out.push_str(unit);
            first = false;
        }
        out.push(')');
    }
}
