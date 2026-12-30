//! The shadows of `box-shadow`.

use std::sync::Arc;

use cssparser::Parser;

use super::{
    color::{Color, parse_color},
    length::{Accept, LengthPercentage, parse_length_percentage},
};
use crate::{
    css::parsing::{Fail, comma_list, keyword, optional},
    limits::MAX_SHADOWS,
};

/// `box-shadow`: the shadows, the topmost one first. An empty list is `none`.
/// Clones share the list.
pub type Shadows = Arc<[Shadow]>;

/// One shadow of a box.
#[derive(Clone, PartialEq, Debug)]
pub struct Shadow {
    /// How far it is moved to the right, as a length.
    pub x: LengthPercentage,
    /// How far it is moved down, as a length.
    pub y: LengthPercentage,
    /// Twice the standard deviation of its blur, as a length.
    pub blur: LengthPercentage,
    /// How much larger than the box it is on each side, as a length. The hole
    /// of an inset shadow is that much smaller than the box.
    pub spread: LengthPercentage,
    /// Its color.
    pub color: Color,
    /// Whether it is inside the padding box rather than outside the border
    /// box.
    pub inset: bool,
}

impl Shadow {
    pub(crate) fn write_css(&self, out: &mut String) {
        self.color.write_css(out);
        for length in [&self.x, &self.y, &self.blur, &self.spread] {
            out.push(' ');
            length.write_css(out);
        }
        if self.inset {
            out.push_str(" inset");
        }
    }
}

/// Parses `none`, or one to [`MAX_SHADOWS`] shadows separated by commas.
pub(crate) fn parse_shadows(input: &mut Parser) -> Result<Shadows, Fail> {
    if keyword(input, "none") {
        return Ok(Arc::new([]));
    }
    Ok(comma_list(input, MAX_SHADOWS, "shadows", parse_shadow)?.into())
}

/// Parses the lengths of a shadow, its color and `inset` in any order. The
/// color and `inset` are optional.
fn parse_shadow(input: &mut Parser) -> Result<Shadow, Fail> {
    let mut lengths = None;
    let mut color = None;
    let mut inset = false;
    loop {
        if !inset && keyword(input, "inset") {
            inset = true;
        } else if lengths.is_none()
            && let Some(x) = optional(input, parse_length)?
        {
            lengths = Some(parse_lengths_after(input, x)?);
        } else if color.is_none()
            && let Some(value) = optional(input, parse_color)?
        {
            color = Some(value);
        } else {
            break;
        }
    }
    let [x, y, blur, spread] = lengths.ok_or(Fail::Invalid)?;
    Ok(Shadow {
        x,
        y,
        blur,
        spread,
        color: color.unwrap_or(Color::CurrentColor),
        inset,
    })
}

fn parse_length(input: &mut Parser) -> Result<LengthPercentage, Fail> {
    const ANY_LENGTH: Accept = Accept {
        percentage: false,
        ..Accept::ANY
    };
    parse_length_percentage(input, ANY_LENGTH)
}

/// Parses the rest of the two to four lengths of a shadow, the first of which
/// is `x`: y, the blur and the spread.
fn parse_lengths_after(
    input: &mut Parser,
    x: LengthPercentage,
) -> Result<[LengthPercentage; 4], Fail> {
    let y = parse_length(input)?;
    let blur = optional(input, |input| {
        parse_length_percentage(input, Accept::NON_NEGATIVE_LENGTH)
    })?;
    let spread = match blur {
        Some(_) => optional(input, parse_length)?,
        None => None,
    };
    let zero = LengthPercentage::ZERO;
    Ok([x, y, blur.unwrap_or(zero.clone()), spread.unwrap_or(zero)])
}
