//! Fonts, text and generated content.

use PropertyValue as V;
use cssparser::{ParseError, Parser, Token};
use smol_str::SmolStr;

use super::{Parsed, keyword_properties};
use crate::css::{
    parsing::{Fail, keyword, one_of, own_error, reserved_name},
    properties::PropertyValue,
    values::{
        AbsoluteSize, Accept, Content, FamilyName, FontFamily, FontSize, FontStretch, FontStyle,
        FontWeight, GenericFamily, LengthPercentage, LineHeight, RelativeFontWeight, Sign, Spacing,
        TextDecorationLine, parse_angle_unit, parse_length_percentage, parse_number, percent,
        refuse_math_but_percentages,
    },
};

keyword_properties! {
    text_align => TextAlign,
    white_space => WhiteSpace,
}

/// The families in order of preference, separated by commas.
pub(in crate::css) fn font_family(input: &mut Parser) -> Parsed {
    let names = input
        .parse_comma_separated(|input| family_name(input).map_err(ParseError::custom))
        .map_err(|error| own_error(error, |_| Fail::Invalid))?;
    Ok(V::FontFamily(FontFamily(names.into())))
}

/// A quoted name, a generic family, or a name written as identifiers. These
/// are joined with single spaces.
fn family_name(input: &mut Parser) -> Result<FamilyName, Fail> {
    if let Ok(name) = input.try_parse(|input| input.expect_string_cloned()) {
        return Ok(FamilyName::Named(SmolStr::new(&*name)));
    }
    let first = input.expect_ident_cloned()?;
    let mut name = first.to_string();
    let mut more = false;
    while let Ok(ident) = input.try_parse(|input| input.expect_ident_cloned()) {
        name.push(' ');
        name.push_str(&ident);
        more = true;
    }
    if !more {
        if let Ok(generic) = GenericFamily::from_ident(&first) {
            return Ok(FamilyName::Generic(generic));
        }
        if reserved_name(&first) {
            return Err(Fail::Invalid);
        }
    }
    Ok(FamilyName::Named(name.into()))
}

pub(in crate::css) fn font_size(input: &mut Parser) -> Parsed {
    let state = input.state();
    if let Ok(ident) = input.expect_ident() {
        let size = if ident.eq_ignore_ascii_case("larger") {
            FontSize::Larger
        } else if ident.eq_ignore_ascii_case("smaller") {
            FontSize::Smaller
        } else {
            FontSize::Keyword(AbsoluteSize::from_ident(ident)?)
        };
        return Ok(V::FontSize(size));
    }
    input.reset(&state);
    parse_length_percentage(input, Accept::NON_NEGATIVE)
        .map(|value| V::FontSize(FontSize::LengthPercentage(value)))
}

pub(in crate::css) fn font_weight(input: &mut Parser) -> Parsed {
    let state = input.state();
    if let Ok(ident) = input.expect_ident() {
        let weight = match () {
            () if ident.eq_ignore_ascii_case("normal") => 400.0,
            () if ident.eq_ignore_ascii_case("bold") => 700.0,
            () => return RelativeFontWeight::from_ident(ident).map(V::RelativeFontWeight),
        };
        return Ok(V::FontWeight(FontWeight(weight)));
    }
    input.reset(&state);
    let weight = parse_number(input, Sign::NonNegative)?;
    if !(1.0..=1000.0).contains(&weight) {
        return Err(Fail::Invalid);
    }
    Ok(V::FontWeight(FontWeight(weight)))
}

/// A keyword. An angle after `oblique` is not supported.
pub(in crate::css) fn font_style(input: &mut Parser) -> Parsed {
    let style = FontStyle::parse(input)?;
    if style == FontStyle::Oblique {
        let state = input.state();
        if let Ok(&Token::Dimension {
            value, ref unit, ..
        }) = input.next()
            && parse_angle_unit(value, unit).is_some()
        {
            return Err(Fail::Unsupported("an angle of `oblique`".to_owned()));
        }
        input.reset(&state);
    }
    Ok(V::FontStyle(style))
}

/// The keywords of `font-stretch` with their percentages.
const STRETCH: [(&str, f32); 9] = [
    ("ultra-condensed", 50.0),
    ("extra-condensed", 62.5),
    ("condensed", 75.0),
    ("semi-condensed", 87.5),
    ("normal", 100.0),
    ("semi-expanded", 112.5),
    ("expanded", 125.0),
    ("extra-expanded", 150.0),
    ("ultra-expanded", 200.0),
];

pub(in crate::css) fn font_stretch(input: &mut Parser) -> Parsed {
    if let Ok(value) = input.try_parse(font_stretch_keyword) {
        return Ok(value);
    }
    refuse_math_but_percentages(input, "on percentages")?;
    let percent = percent(input.expect_percentage()?);
    if percent < 0.0 {
        return Err(Fail::Invalid);
    }
    Ok(V::FontStretch(FontStretch(percent)))
}

/// `font-stretch` as a keyword, the only form the `font` shorthand takes.
pub(in crate::css) fn font_stretch_keyword(input: &mut Parser) -> Parsed {
    let ident = input.expect_ident()?;
    let (_, percent) = STRETCH
        .iter()
        .find(|(name, _)| ident.eq_ignore_ascii_case(name))
        .ok_or(Fail::Invalid)?;
    Ok(V::FontStretch(FontStretch(*percent)))
}

pub(in crate::css) fn line_height(input: &mut Parser) -> Parsed {
    if keyword(input, "normal") {
        return Ok(V::LineHeight(LineHeight::Normal));
    }
    if let Ok(number) = input.try_parse(|input| parse_number(input, Sign::NonNegative)) {
        return Ok(V::LineHeight(LineHeight::Number(number)));
    }
    let accept = Accept {
        number: true,
        ..Accept::NON_NEGATIVE
    };
    parse_length_percentage(input, accept).map(|value| V::LineHeight(LineHeight::Length(value)))
}

/// `letter-spacing` and `word-spacing`: `normal` or a length. A percentage is
/// not supported.
pub(in crate::css) fn spacing(input: &mut Parser) -> Parsed {
    if keyword(input, "normal") {
        return Ok(V::Spacing(Spacing::Normal));
    }
    match parse_length_percentage(input, Accept::ANY)? {
        LengthPercentage::Percentage(_) => Err(Fail::Unsupported("a percentage".to_owned())),
        LengthPercentage::Calc(calc) if calc.percentage != 0.0 => {
            Err(Fail::Unsupported("a percentage".to_owned()))
        }
        value => Ok(V::Spacing(Spacing::Length(value))),
    }
}

/// `none`, or `underline` and `line-through` in any order.
pub(in crate::css) fn text_decoration_line(input: &mut Parser) -> Parsed {
    if keyword(input, "none") {
        return Ok(V::TextDecorationLine(TextDecorationLine::NONE));
    }
    let mut line = TextDecorationLine::NONE;
    loop {
        let state = input.state();
        let Ok(ident) = input.expect_ident() else {
            input.reset(&state);
            break;
        };
        if ident.eq_ignore_ascii_case("underline") && !line.underline {
            line.underline = true;
        } else if ident.eq_ignore_ascii_case("line-through") && !line.line_through {
            line.line_through = true;
        } else if ident.eq_ignore_ascii_case("overline") || ident.eq_ignore_ascii_case("blink") {
            return Err(Fail::unsupported_keyword(ident));
        } else {
            input.reset(&state);
            break;
        }
    }
    if line == TextDecorationLine::NONE {
        return Err(Fail::Invalid);
    }
    Ok(V::TextDecorationLine(line))
}

/// `normal`, `none`, or strings, which are joined.
pub(in crate::css) fn content(input: &mut Parser) -> Parsed {
    const KEYWORDS: &[&str] = &[
        "open-quote",
        "close-quote",
        "no-open-quote",
        "no-close-quote",
    ];
    const FUNCTIONS: &[&str] = &["attr", "counter", "counters", "url"];
    for (name, value) in [("normal", Content::Normal), ("none", Content::None)] {
        if keyword(input, name) {
            return Ok(V::Content(value));
        }
    }
    let mut text = String::new();
    loop {
        match input.next()? {
            Token::QuotedString(part) => text.push_str(part),
            Token::Ident(name) if one_of(name, KEYWORDS) => {
                return Err(Fail::unsupported_keyword(name));
            }
            Token::UnquotedUrl(_) => return Err(Fail::unsupported_function("url")),
            Token::Function(name) if one_of(name, FUNCTIONS) => {
                return Err(Fail::unsupported_function(name));
            }
            _ => return Err(Fail::Invalid),
        }
        if input.is_exhausted() {
            return Ok(V::Content(Content::Text(text.into())));
        }
    }
}
