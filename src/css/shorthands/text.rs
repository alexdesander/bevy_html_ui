//! `font` and `text-decoration`.

use cssparser::Parser;

use super::{fill, initial};
use crate::css::{
    parsing::{Fail, keyword, keyword_or, one_of, optional, slash},
    properties::{
        PropertyId, PropertyValue,
        text::{
            font_family, font_size, font_stretch_keyword, font_style, font_weight, line_height,
            text_decoration_line,
        },
    },
    values::{Accept, parse_color, parse_length_percentage},
};

/// `[ style || weight || stretch || variant ]? size [ / line-height ]?
/// family`, where `normal` may stand for any of the first four. The fonts of
/// the system are not supported.
pub(super) fn font(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    const SYSTEM_FONTS: &[&str] = &[
        "caption",
        "icon",
        "menu",
        "message-box",
        "small-caption",
        "status-bar",
    ];
    keyword_or(input, SYSTEM_FONTS, |_| Ok(()))?;

    let (mut style, mut weight, mut stretch) = (None, None, None);
    for _ in 0..4 {
        if keyword(input, "normal")
            || fill(&mut style, input, font_style)?
            || fill(&mut weight, input, font_weight)?
            || fill(&mut stretch, input, font_stretch_keyword)?
        {
            continue;
        }
        if keyword(input, "small-caps") {
            return Err(Fail::unsupported_keyword("small-caps"));
        }
        break;
    }
    let size = font_size(input)?;
    let line_height = if slash(input) {
        line_height(input)?
    } else {
        initial(PropertyId::LineHeight)
    };
    let family = font_family(input)?;
    Ok(vec![
        style.unwrap_or_else(|| initial(PropertyId::FontStyle)),
        weight.unwrap_or_else(|| initial(PropertyId::FontWeight)),
        stretch.unwrap_or_else(|| initial(PropertyId::FontStretch)),
        size,
        line_height,
        family,
    ])
}

/// The line, which is the only supported part of `text-decoration`.
pub(super) fn text_decoration(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let line = optional(input, text_decoration_line)?;
    if !input.is_exhausted() && other_decoration(input) {
        return Err(Fail::Unsupported("a style, color or thickness".to_owned()));
    }
    Ok(vec![line.ok_or(Fail::Invalid)?])
}

/// Whether a style, a color or a thickness of `text-decoration` comes next.
/// Takes nothing.
fn other_decoration(input: &mut Parser) -> bool {
    const STYLES: &[&str] = &[
        "solid",
        "double",
        "dotted",
        "dashed",
        "wavy",
        "auto",
        "from-font",
    ];
    let state = input.state();
    let style = matches!(input.expect_ident(), Ok(ident) if one_of(ident, STYLES));
    input.reset(&state);
    let other = style
        || input.try_parse(parse_color).is_ok()
        || input
            .try_parse(|input| parse_length_percentage(input, Accept::ANY))
            .is_ok();
    input.reset(&state);
    other
}
