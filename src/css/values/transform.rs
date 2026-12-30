//! `transform` with its 2D functions, and `transform-origin`.

use std::sync::Arc;

use cssparser::{Parser, Token};

use super::{
    length::{Accept, Length, LengthPercentage, parse_length_percentage},
    number::{parse_angle, parse_comma_numbers, parse_factor, write_number, write_separated},
    position::{Position2, PositionSyntax, parse_position},
};
use crate::{
    css::parsing::{Fail, comma, keyword, nested, one_of, optional},
    limits::MAX_TRANSFORM_FUNCTIONS,
};

/// One function of `transform`.
#[derive(Clone, PartialEq, Debug)]
pub enum TransformFunction {
    /// `translate()` along x and y. Percentages are of the border box.
    Translate(LengthPercentage, LengthPercentage),
    /// `scale()` along x and y.
    Scale(f32, f32),
    /// `rotate()` by degrees clockwise.
    Rotate(f32),
    /// `skew()` by degrees along x and y.
    Skew(f32, f32),
    /// `matrix()`.
    Matrix([f32; 6]),
}

impl TransformFunction {
    /// The function with `length` applied to its lengths and percentages.
    pub(crate) fn map(&self, length: impl Fn(&LengthPercentage) -> LengthPercentage) -> Self {
        match self {
            TransformFunction::Translate(x, y) => {
                TransformFunction::Translate(length(x), length(y))
            }
            function => function.clone(),
        }
    }

    /// Whether its effect depends on the size of the box.
    pub(crate) fn depends_on_box(&self) -> bool {
        match self {
            TransformFunction::Translate(x, y) => [x, y]
                .iter()
                .any(|value| !matches!(value, LengthPercentage::Length(Length::Px(_)))),
            _ => false,
        }
    }

    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            TransformFunction::Translate(x, y) => {
                out.push_str("translate(");
                x.write_css(out);
                out.push_str(", ");
                y.write_css(out);
                out.push(')');
            }
            TransformFunction::Scale(x, y) => write_function(out, "scale", &[*x, *y], ""),
            TransformFunction::Rotate(angle) => write_function(out, "rotate", &[*angle], "deg"),
            TransformFunction::Skew(x, y) => write_function(out, "skew", &[*x, *y], "deg"),
            TransformFunction::Matrix(matrix) => write_function(out, "matrix", matrix, ""),
        }
    }
}

/// Writes the function `name` with `arguments`, each with `unit` after it.
fn write_function(out: &mut String, name: &str, arguments: &[f32], unit: &str) {
    out.push_str(name);
    out.push('(');
    write_separated(out, ", ", arguments, |number, out| {
        write_number(out, *number);
        out.push_str(unit);
    });
    out.push(')');
}

/// The transform functions of CSS that are not supported.
const UNSUPPORTED: &[&str] = &[
    "matrix3d",
    "perspective",
    "rotate3d",
    "rotatex",
    "rotatey",
    "rotatez",
    "scale3d",
    "scalez",
    "translate3d",
    "translatez",
];

/// Parses `none`, which is an empty list, or the functions of `transform`.
pub(crate) fn parse_transform(input: &mut Parser) -> Result<Arc<[TransformFunction]>, Fail> {
    if keyword(input, "none") {
        return Ok(Arc::new([]));
    }
    let mut functions = Vec::new();
    while !input.is_exhausted() {
        if functions.len() == MAX_TRANSFORM_FUNCTIONS {
            return Err(Fail::too_many(
                MAX_TRANSFORM_FUNCTIONS,
                "transform functions",
            ));
        }
        functions.push(parse_function(input)?);
    }
    if functions.is_empty() {
        return Err(Fail::Invalid);
    }
    Ok(functions.into())
}

fn parse_function(input: &mut Parser) -> Result<TransformFunction, Fail> {
    let name = match input.next()? {
        Token::Function(name) => name.clone(),
        _ => return Err(Fail::Invalid),
    };
    if one_of(&name, UNSUPPORTED) {
        return Err(Fail::unsupported_function(&name));
    }
    nested(input, |input| {
        let function = parse_arguments(&name, input)?;
        input.expect_exhausted()?;
        Ok(function)
    })
}

/// Parses the arguments of the function `name`.
fn parse_arguments(name: &str, input: &mut Parser) -> Result<TransformFunction, Fail> {
    use TransformFunction as F;
    let length = |input: &mut Parser| parse_length_percentage(input, Accept::ANY);
    Ok(cssparser::match_ignore_ascii_case! { name,
        "translate" => {
            let x = length(input)?;
            F::Translate(x, second_argument(input, length)?.unwrap_or(LengthPercentage::ZERO))
        },
        "translatex" => F::Translate(length(input)?, LengthPercentage::ZERO),
        "translatey" => F::Translate(LengthPercentage::ZERO, length(input)?),
        "scale" => {
            let x = parse_factor(input)?;
            F::Scale(x, second_argument(input, parse_factor)?.unwrap_or(x))
        },
        "scalex" => F::Scale(parse_factor(input)?, 1.0),
        "scaley" => F::Scale(1.0, parse_factor(input)?),
        "rotate" => F::Rotate(parse_angle(input)?),
        "skew" => {
            let x = parse_angle(input)?;
            F::Skew(x, second_argument(input, parse_angle)?.unwrap_or(0.0))
        },
        "skewx" => F::Skew(parse_angle(input)?, 0.0),
        "skewy" => F::Skew(0.0, parse_angle(input)?),
        "matrix" => F::Matrix(parse_comma_numbers(input)?),
        _ => return Err(Fail::Invalid),
    })
}

/// Parses the second argument of a function, if there is one.
fn second_argument<T>(
    input: &mut Parser,
    parse: impl FnOnce(&mut Parser) -> Result<T, Fail>,
) -> Result<Option<T>, Fail> {
    if comma(input) {
        parse(input).map(Some)
    } else {
        Ok(None)
    }
}

/// Parses `transform-origin`. A depth, its third part, is not supported.
pub(crate) fn parse_transform_origin(input: &mut Parser) -> Result<Position2, Fail> {
    let origin = parse_position(input, PositionSyntax::TwoParts)?;
    let depth = optional(input, |input| parse_length_percentage(input, Accept::ANY))?;
    match depth {
        None => Ok(origin),
        Some(LengthPercentage::Percentage(_)) => Err(Fail::Invalid),
        Some(_) => Err(Fail::Unsupported("a depth of the origin".to_owned())),
    }
}
