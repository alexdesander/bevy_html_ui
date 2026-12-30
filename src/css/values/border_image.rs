//! The parts of `border-image` besides its image.

use cssparser::{Parser, Token};

use super::{
    background::RepeatStyle,
    length::{Accept, LengthPercentage, parse_length_percentage},
    number::{Sign, finite, parse_number, write_number},
};
use crate::css::parsing::{Fail, four_sides, keyword, optional};

/// `border-image-slice`: where the four lines are that cut the image into nine
/// areas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BorderImageSlice {
    /// The distances of the lines from the top, right, bottom and left.
    pub sides: [Slice; 4],
    /// `fill`: whether the middle area is painted.
    pub fill: bool,
}

/// How far a line is from its side of the image.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slice {
    /// In pixels of the image. For an image without a size of its own, these
    /// are CSS pixels.
    Number(f32),
    /// A fraction of the image's side.
    Percentage(f32),
}

/// `border-image-width` of one side: how wide the area along it is.
#[derive(Clone, PartialEq, Debug)]
pub enum BorderImageWidth {
    /// The size of the slice.
    Auto,
    /// Times the border's width.
    Number(f32),
    /// A length, or a percentage of the area the image covers.
    LengthPercentage(LengthPercentage),
}

/// `border-image-outset` of one side: how far the image reaches beyond the
/// border box.
#[derive(Clone, PartialEq, Debug)]
pub enum BorderImageOutset {
    /// Times the border's width.
    Number(f32),
    /// A length.
    Length(LengthPercentage),
}

/// `border-image-repeat`: how the areas along the sides and the middle area
/// are filled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BorderImageRepeat {
    /// Along x.
    pub x: BorderImageFill,
    /// Along y.
    pub y: BorderImageFill,
}

/// How an area of a border image is filled along one axis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BorderImageFill {
    /// `stretch`: by one tile.
    Stretch,
    /// By several tiles: `repeat` centers them, `round` makes a whole number
    /// of them fit, and `space` leaves gaps between them. Never
    /// [`RepeatStyle::NoRepeat`].
    Tiles(RepeatStyle),
}

impl BorderImageSlice {
    /// `100%`, the initial value.
    pub const INITIAL: BorderImageSlice = BorderImageSlice {
        sides: [Slice::Percentage(1.0); 4],
        fill: false,
    };

    pub(crate) fn write_css(self, out: &mut String) {
        write_sides(&self.sides, out, |side, out| match *side {
            Slice::Number(number) => write_number(out, number),
            Slice::Percentage(fraction) => LengthPercentage::Percentage(fraction).write_css(out),
        });
        if self.fill {
            out.push_str(" fill");
        }
    }
}

impl BorderImageWidth {
    /// `1`, the initial value.
    pub const INITIAL: [BorderImageWidth; 4] = [const { BorderImageWidth::Number(1.0) }; 4];

    pub(crate) fn write_css(sides: &[BorderImageWidth; 4], out: &mut String) {
        write_sides(sides, out, |side, out| match side {
            BorderImageWidth::Auto => out.push_str("auto"),
            BorderImageWidth::Number(number) => write_number(out, *number),
            BorderImageWidth::LengthPercentage(value) => value.write_css(out),
        });
    }
}

impl BorderImageOutset {
    /// `0`, the initial value.
    pub const INITIAL: [BorderImageOutset; 4] = [const { BorderImageOutset::Number(0.0) }; 4];

    pub(crate) fn write_css(sides: &[BorderImageOutset; 4], out: &mut String) {
        write_sides(sides, out, |side, out| match side {
            BorderImageOutset::Number(number) => write_number(out, *number),
            BorderImageOutset::Length(value) => value.write_css(out),
        });
    }
}

impl BorderImageRepeat {
    /// `stretch`, the initial value.
    pub const INITIAL: BorderImageRepeat = BorderImageRepeat {
        x: BorderImageFill::Stretch,
        y: BorderImageFill::Stretch,
    };

    pub(crate) fn write_css(self, out: &mut String) {
        out.push_str(self.x.as_str());
        if self.x != self.y {
            out.push(' ');
            out.push_str(self.y.as_str());
        }
    }
}

impl BorderImageFill {
    /// The keyword.
    pub fn as_str(self) -> &'static str {
        match self {
            BorderImageFill::Stretch => "stretch",
            BorderImageFill::Tiles(style) => style.as_str(),
        }
    }

    fn parse(input: &mut Parser) -> Result<BorderImageFill, Fail> {
        let ident = input.expect_ident()?;
        if ident.eq_ignore_ascii_case("stretch") {
            return Ok(BorderImageFill::Stretch);
        }
        match RepeatStyle::from_ident(ident)? {
            RepeatStyle::NoRepeat => Err(Fail::Invalid),
            style => Ok(BorderImageFill::Tiles(style)),
        }
    }
}

/// Writes the values of the top, right, bottom and left side, leaving out
/// those that follow from the others.
fn write_sides<T: PartialEq>(
    [top, right, bottom, left]: &[T; 4],
    out: &mut String,
    write: impl Fn(&T, &mut String),
) {
    let sides = [top, right, bottom, left];
    let count = if left != right {
        4
    } else if bottom != top {
        3
    } else if right != top {
        2
    } else {
        1
    };
    for (index, side) in sides[..count].iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        write(side, out);
    }
}

/// Parses the four slices, with `fill` before or after them.
pub(crate) fn parse_border_image_slice(input: &mut Parser) -> Result<BorderImageSlice, Fail> {
    let before = keyword(input, "fill");
    let sides = four_sides(input, |input| match input.try_parse(parse_percentage) {
        Ok(fraction) => Ok(Slice::Percentage(fraction)),
        Err(_) => parse_number(input, Sign::NonNegative).map(Slice::Number),
    })?;
    Ok(BorderImageSlice {
        sides,
        fill: before || keyword(input, "fill"),
    })
}

/// Parses a percentage that is not negative, or a `calc()` of percentages, into
/// a fraction.
fn parse_percentage(input: &mut Parser) -> Result<f32, Fail> {
    const LENGTH: Accept = Accept::NON_NEGATIVE_LENGTH;
    if input
        .try_parse(|input| parse_length_percentage(input, LENGTH))
        .is_ok()
    {
        return Err(Fail::Invalid);
    }
    match parse_length_percentage(input, Accept::NON_NEGATIVE)? {
        LengthPercentage::Percentage(fraction) => Ok(fraction),
        // A `calc()` whose percentages cancel out.
        LengthPercentage::Length(length) if length.value() == 0.0 => Ok(0.0),
        _ => Err(Fail::Invalid),
    }
}

/// Parses the widths of the four sides.
pub(crate) fn parse_border_image_width(input: &mut Parser) -> Result<[BorderImageWidth; 4], Fail> {
    const ACCEPT: Accept = Accept {
        number: true,
        ..Accept::NON_NEGATIVE
    };
    four_sides(input, |input| {
        if keyword(input, "auto") {
            return Ok(BorderImageWidth::Auto);
        }
        if let Some(number) = parse_plain_number(input)? {
            return Ok(BorderImageWidth::Number(number));
        }
        parse_length_percentage(input, ACCEPT).map(BorderImageWidth::LengthPercentage)
    })
}

/// Parses the outsets of the four sides.
pub(crate) fn parse_border_image_outset(
    input: &mut Parser,
) -> Result<[BorderImageOutset; 4], Fail> {
    const ACCEPT: Accept = Accept {
        number: true,
        ..Accept::NON_NEGATIVE_LENGTH
    };
    four_sides(input, |input| {
        if let Some(number) = parse_plain_number(input)? {
            return Ok(BorderImageOutset::Number(number));
        }
        parse_length_percentage(input, ACCEPT).map(BorderImageOutset::Length)
    })
}

/// Takes a number that is not negative if the next token is a number.
fn parse_plain_number(input: &mut Parser) -> Result<Option<f32>, Fail> {
    let state = input.state();
    if let Ok(&Token::Number { value, .. }) = input.next() {
        return if value >= 0.0 {
            Ok(Some(finite(value)))
        } else {
            Err(Fail::Invalid)
        };
    }
    input.reset(&state);
    Ok(None)
}

/// Parses how the areas are filled along x and, if it differs, along y.
pub(crate) fn parse_border_image_repeat(input: &mut Parser) -> Result<BorderImageRepeat, Fail> {
    let x = BorderImageFill::parse(input)?;
    let y = optional(input, BorderImageFill::parse)?.unwrap_or(x);
    Ok(BorderImageRepeat { x, y })
}
