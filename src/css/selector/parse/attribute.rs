//! Attribute selectors such as `[lang|=en]`.

use cssparser::{Parser, Token};
use smol_str::SmolStr;

use super::{
    super::{AttributeOperator, AttributeSelector},
    Parsed, fail_at, skip_whitespace,
};
use crate::dom::lowercase;

/// Parses the inside of `[...]`.
pub(super) fn parse_attribute(input: &mut Parser) -> Parsed<AttributeSelector> {
    let name = parse_name(input)?;
    let Some(operator) = parse_operator(input)? else {
        return Ok(AttributeSelector {
            name,
            test: None,
            case_insensitive: false,
        });
    };
    let at = skip_whitespace(input);
    let value: SmolStr = match input.next() {
        Ok(Token::Ident(value) | Token::QuotedString(value)) => value.as_ref().into(),
        _ => return fail_at(at, "an attribute value must be a name or a string"),
    };
    let case_insensitive =
        parse_case_flag(input)? || CASE_INSENSITIVE_ATTRIBUTES.contains(&name.as_str());
    Ok(AttributeSelector {
        name,
        test: Some((operator, value)),
        case_insensitive,
    })
}

/// Parses the name, and makes it lowercase.
fn parse_name(input: &mut Parser) -> Parsed<SmolStr> {
    const NO_NAMESPACES: &str = "namespaces in selectors are not supported";
    let at = skip_whitespace(input);
    let name = match input.next() {
        Ok(Token::Ident(name)) => lowercase(name),
        Ok(Token::Delim('*' | '|')) => return fail_at(at, NO_NAMESPACES),
        _ => return fail_at(at, "an attribute selector must start with a name"),
    };
    let state = input.state();
    if let Ok(Token::Delim('|')) = input.next_including_whitespace() {
        return fail_at(at, NO_NAMESPACES);
    }
    input.reset(&state);
    Ok(name)
}

/// Parses the operator after the name. `None` if nothing follows the name.
fn parse_operator(input: &mut Parser) -> Parsed<Option<AttributeOperator>> {
    let at = skip_whitespace(input);
    Ok(Some(match input.next() {
        Err(_) => return Ok(None),
        Ok(Token::Delim('=')) => AttributeOperator::Equal,
        Ok(Token::IncludeMatch) => AttributeOperator::Includes,
        Ok(Token::DashMatch) => AttributeOperator::DashMatch,
        Ok(Token::PrefixMatch) => AttributeOperator::Prefix,
        Ok(Token::SuffixMatch) => AttributeOperator::Suffix,
        Ok(Token::SubstringMatch) => AttributeOperator::Substring,
        Ok(_) => return fail_at(at, "expected `=`, `~=`, `|=`, `^=`, `$=` or `*=`"),
    }))
}

/// Parses what follows the value, which can only be the flag `i`. Returns
/// whether it is there.
fn parse_case_flag(input: &mut Parser) -> Parsed<bool> {
    const OTHER: &str = "an attribute selector may end only in `i` or `s`";
    let at = skip_whitespace(input);
    match input.next() {
        Err(_) => return Ok(false),
        Ok(Token::Ident(word)) if word.eq_ignore_ascii_case("i") => {}
        // Chromium does not support `s` either.
        Ok(Token::Ident(word)) if word.eq_ignore_ascii_case("s") => {
            return fail_at(at, "the `s` flag of attribute selectors is not supported");
        }
        Ok(_) => return fail_at(at, OTHER),
    }
    let at = skip_whitespace(input);
    if input.next().is_ok() {
        return fail_at(at, OTHER);
    }
    Ok(true)
}

/// The attributes whose values HTML compares without regard to ASCII case in
/// selectors that have no flag.
const CASE_INSENSITIVE_ATTRIBUTES: &[&str] = &[
    "accept",
    "accept-charset",
    "align",
    "alink",
    "axis",
    "bgcolor",
    "charset",
    "checked",
    "clear",
    "codetype",
    "color",
    "compact",
    "declare",
    "defer",
    "dir",
    "direction",
    "disabled",
    "enctype",
    "face",
    "frame",
    "hreflang",
    "http-equiv",
    "lang",
    "language",
    "link",
    "media",
    "method",
    "multiple",
    "nohref",
    "noresize",
    "noshade",
    "nowrap",
    "readonly",
    "rel",
    "rev",
    "rules",
    "scope",
    "scrolling",
    "selected",
    "shape",
    "target",
    "text",
    "type",
    "valign",
    "valuetype",
    "vlink",
];
