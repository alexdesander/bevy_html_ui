//! Borders, their corners and `border-image`.

use std::sync::Arc;

use PropertyValue as V;
use cssparser::Parser;

use super::{Parsed, keyword_properties};
use crate::css::{
    parsing::Fail,
    properties::PropertyValue,
    values::{
        Accept, CornerRadius, LengthPercentage, parse_border_image_outset,
        parse_border_image_repeat, parse_border_image_slice, parse_border_image_width, parse_image,
        parse_length_percentage,
    },
};

keyword_properties! {
    border_style => BorderStyle,
}

/// `thin`, `medium`, `thick` or a length that is not negative.
pub(in crate::css) fn line_width(input: &mut Parser) -> Parsed {
    let state = input.state();
    if let Ok(ident) = input.expect_ident() {
        let width = match () {
            () if ident.eq_ignore_ascii_case("thin") => 1.0,
            () if ident.eq_ignore_ascii_case("medium") => 3.0,
            () if ident.eq_ignore_ascii_case("thick") => 5.0,
            () => return Err(Fail::Invalid),
        };
        return Ok(V::LengthPercentage(LengthPercentage::px(width)));
    }
    input.reset(&state);
    parse_length_percentage(input, Accept::NON_NEGATIVE_LENGTH).map(V::LengthPercentage)
}

/// The horizontal and, if it differs, the vertical radius, as lengths or
/// percentages that are not negative.
pub(in crate::css) fn corner_radius(input: &mut Parser) -> Parsed {
    let horizontal = parse_length_percentage(input, Accept::NON_NEGATIVE)?;
    let vertical = input
        .try_parse(|input| parse_length_percentage(input, Accept::NON_NEGATIVE))
        .unwrap_or_else(|_| horizontal.clone());
    Ok(V::CornerRadius(CornerRadius {
        horizontal,
        vertical,
    }))
}

pub(in crate::css) fn border_image_source(input: &mut Parser) -> Parsed {
    parse_image(input).map(V::Image)
}

pub(in crate::css) fn border_image_slice(input: &mut Parser) -> Parsed {
    parse_border_image_slice(input).map(V::BorderImageSlice)
}

pub(in crate::css) fn border_image_width(input: &mut Parser) -> Parsed {
    parse_border_image_width(input).map(|sides| V::BorderImageWidths(Arc::new(sides)))
}

pub(in crate::css) fn border_image_outset(input: &mut Parser) -> Parsed {
    parse_border_image_outset(input).map(|sides| V::BorderImageOutsets(Arc::new(sides)))
}

pub(in crate::css) fn border_image_repeat(input: &mut Parser) -> Parsed {
    parse_border_image_repeat(input).map(V::BorderImageRepeat)
}
