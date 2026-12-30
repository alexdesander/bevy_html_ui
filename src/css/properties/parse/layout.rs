//! `display`, sizes, margins, positioning, flexbox and scrolling.

use PropertyValue as V;
use cssparser::Parser;

use super::{Parsed, keyword_properties};
use crate::css::{
    parsing::{Fail, keyword, keyword_or},
    properties::PropertyValue,
    values::{
        Accept, Display, Gap, LengthPercentageNone, Sign, VerticalAlign, ZIndex,
        parse_length_percentage, parse_length_percentage_auto, parse_number, refuse_math,
    },
};

keyword_properties! {
    align_content => AlignContent,
    align_items => AlignItems,
    align_self => AlignSelf,
    box_sizing => BoxSizing,
    flex_direction => FlexDirection,
    flex_wrap => FlexWrap,
    justify_content => JustifyContent,
    overflow => Overflow,
    position => Position,
    scroll_behavior => ScrollBehavior,
    scrollbar_width => ScrollbarWidth,
    visibility => Visibility,
}

/// A single keyword, or the two or three keywords of the standard: an outer
/// type, an inner type and `list-item`, in any order.
pub(in crate::css) fn display(input: &mut Parser) -> Parsed {
    let mut idents = vec![input.expect_ident()?.to_ascii_lowercase()];
    while idents.len() < 3 {
        match input.try_parse(|input| input.expect_ident().map(|i| i.to_ascii_lowercase())) {
            Ok(ident) => idents.push(ident),
            Err(_) => break,
        }
    }
    if let [ident] = &idents[..] {
        return Display::from_ident(ident).map(V::Display);
    }
    display_of_keywords(&idents).map(V::Display)
}

/// The single keyword that several lowercase keywords of `display` equal.
fn display_of_keywords(idents: &[String]) -> Result<Display, Fail> {
    let (mut outside, mut inside, mut list_item) = (None, None, false);
    for ident in idents {
        let ident = ident.as_str();
        match ident {
            "block" | "inline" | "run-in" if outside.is_none() => outside = Some(ident),
            "flow" | "flow-root" | "table" | "flex" | "grid" | "ruby" | "math"
                if inside.is_none() =>
            {
                inside = Some(ident)
            }
            "list-item" if !list_item => list_item = true,
            _ => return Err(Fail::Invalid),
        }
    }
    let valid = if list_item {
        matches!(inside, None | Some("flow" | "flow-root"))
    } else {
        outside.is_some() && inside.is_some()
    };
    if !valid {
        return Err(Fail::Invalid);
    }
    match (outside, inside, list_item) {
        (Some("block"), Some("flow"), false) => Ok(Display::Block),
        (Some("inline"), Some("flow"), false) => Ok(Display::Inline),
        (Some("inline"), Some("flow-root"), false) => Ok(Display::InlineBlock),
        (Some("block"), Some("flex"), false) => Ok(Display::Flex),
        (Some("inline"), Some("flex"), false) => Ok(Display::InlineFlex),
        _ => Err(Fail::unsupported_keyword(&idents.join(" "))),
    }
}

/// The sizes that depend on the content, which are not supported.
const INTRINSIC: &[&str] = &["min-content", "max-content", "fit-content", "stretch"];

/// `width`, `height`, `min-width` and `min-height`: `auto`, or a length or
/// percentage that is not negative.
pub(in crate::css) fn size(input: &mut Parser) -> Parsed {
    parse_length_percentage_auto(input, Accept::NON_NEGATIVE, INTRINSIC)
        .map(V::LengthPercentageAuto)
}

/// `max-width` and `max-height`.
pub(in crate::css) fn max_size(input: &mut Parser) -> Parsed {
    if keyword(input, "none") {
        return Ok(V::LengthPercentageNone(LengthPercentageNone::None));
    }
    let value = keyword_or(input, INTRINSIC, |input| {
        parse_length_percentage(input, Accept::NON_NEGATIVE)
    })?;
    Ok(V::LengthPercentageNone(
        LengthPercentageNone::LengthPercentage(value),
    ))
}

/// Margins and insets: `auto`, or a length or percentage of any sign.
pub(in crate::css) fn length_auto(input: &mut Parser) -> Parsed {
    parse_length_percentage_auto(input, Accept::ANY, &[]).map(V::LengthPercentageAuto)
}

pub(in crate::css) fn padding(input: &mut Parser) -> Parsed {
    parse_length_percentage(input, Accept::NON_NEGATIVE).map(V::LengthPercentage)
}

pub(in crate::css) fn z_index(input: &mut Parser) -> Parsed {
    if keyword(input, "auto") {
        return Ok(V::ZIndex(ZIndex::Auto));
    }
    refuse_math(input, "on numbers")?;
    Ok(V::ZIndex(ZIndex::Integer(input.expect_integer()?)))
}

pub(in crate::css) fn integer(input: &mut Parser) -> Parsed {
    refuse_math(input, "on numbers")?;
    Ok(V::Integer(input.expect_integer()?))
}

pub(in crate::css) fn flex_factor(input: &mut Parser) -> Parsed {
    parse_number(input, Sign::NonNegative).map(V::Number)
}

pub(in crate::css) fn flex_basis(input: &mut Parser) -> Parsed {
    const UNSUPPORTED: &[&str] = &["content", "min-content", "max-content", "fit-content"];
    parse_length_percentage_auto(input, Accept::NON_NEGATIVE, UNSUPPORTED)
        .map(V::LengthPercentageAuto)
}

pub(in crate::css) fn gap(input: &mut Parser) -> Parsed {
    if keyword(input, "normal") {
        return Ok(V::Gap(Gap::Normal));
    }
    parse_length_percentage(input, Accept::NON_NEGATIVE)
        .map(|value| V::Gap(Gap::LengthPercentage(value)))
}

/// A keyword. A length is not supported.
pub(in crate::css) fn vertical_align(input: &mut Parser) -> Parsed {
    if input
        .try_parse(|input| parse_length_percentage(input, Accept::ANY))
        .is_ok()
    {
        return Err(Fail::Unsupported("a length".to_owned()));
    }
    VerticalAlign::parse(input).map(V::VerticalAlign)
}
