//! What is painted, and where: colors, backgrounds, shadows, images and
//! transforms. Also the properties of the user interface.

use PropertyValue as V;
use cssparser::{Parser, Token};

use super::{Parsed, keyword_properties};
use crate::css::{
    parsing::{Fail, keyword, keyword_or, one_of},
    properties::PropertyValue,
    values::{
        BoxArea, Color, Cursor, PositionSyntax, parse_background_repeat, parse_background_size,
        parse_color, parse_factor, parse_image, parse_layers, parse_position, parse_position_x,
        parse_position_y, parse_shadows, parse_transform, parse_transform_origin,
    },
};

keyword_properties! {
    appearance => Appearance,
    image_rendering => ImageRendering,
    object_fit => ObjectFit,
    pointer_events => PointerEvents,
}

/// A keyword. Images, which may come before it, are not supported.
pub(in crate::css) fn cursor(input: &mut Parser) -> Parsed {
    match input.next()? {
        Token::Ident(ident) => Cursor::from_ident(ident).map(V::Cursor),
        Token::UnquotedUrl(_) => Err(Fail::unsupported_function("url")),
        Token::Function(name) if one_of(name, &["url", "image-set", "-webkit-image-set"]) => {
            Err(Fail::unsupported_function(name))
        }
        _ => Err(Fail::Invalid),
    }
}

pub(in crate::css) fn color(input: &mut Parser) -> Parsed {
    parse_color(input).map(V::Color)
}

pub(in crate::css) fn accent_color(input: &mut Parser) -> Parsed {
    color_or_auto(input).map(V::AccentColor)
}

pub(in crate::css) fn caret_color(input: &mut Parser) -> Parsed {
    color_or_auto(input).map(V::CaretColor)
}

/// A color, or `None` for `auto`.
fn color_or_auto(input: &mut Parser) -> Result<Option<Color>, Fail> {
    if keyword(input, "auto") {
        return Ok(None);
    }
    parse_color(input).map(Some)
}

pub(in crate::css) fn background_image(input: &mut Parser) -> Parsed {
    parse_layers(input, parse_image).map(V::Images)
}

pub(in crate::css) fn background_position_x(input: &mut Parser) -> Parsed {
    parse_layers(input, parse_position_x).map(V::Positions)
}

pub(in crate::css) fn background_position_y(input: &mut Parser) -> Parsed {
    parse_layers(input, parse_position_y).map(V::Positions)
}

pub(in crate::css) fn background_size(input: &mut Parser) -> Parsed {
    parse_layers(input, parse_background_size).map(V::BackgroundSizes)
}

pub(in crate::css) fn background_repeat(input: &mut Parser) -> Parsed {
    parse_layers(input, parse_background_repeat).map(V::BackgroundRepeats)
}

pub(in crate::css) fn background_origin(input: &mut Parser) -> Parsed {
    parse_layers(input, BoxArea::parse).map(V::BoxAreas)
}

pub(in crate::css) fn background_clip(input: &mut Parser) -> Parsed {
    const UNSUPPORTED: &[&str] = &["text", "border-area"];
    parse_layers(input, |input| {
        keyword_or(input, UNSUPPORTED, BoxArea::parse)
    })
    .map(V::BoxAreas)
}

pub(in crate::css) fn box_shadow(input: &mut Parser) -> Parsed {
    parse_shadows(input).map(V::Shadows)
}

pub(in crate::css) fn object_position(input: &mut Parser) -> Parsed {
    parse_position(input, PositionSyntax::Position).map(V::Position2)
}

pub(in crate::css) fn transform(input: &mut Parser) -> Parsed {
    parse_transform(input).map(V::Transform)
}

pub(in crate::css) fn transform_origin(input: &mut Parser) -> Parsed {
    parse_transform_origin(input).map(V::Position2)
}

pub(in crate::css) fn opacity(input: &mut Parser) -> Parsed {
    parse_factor(input).map(V::Number)
}
