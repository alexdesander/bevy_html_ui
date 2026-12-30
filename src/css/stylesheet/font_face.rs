//! Parses `@font-face`.

use cssparser::{
    AtRuleParser, BasicParseErrorKind, CowRcStr, DeclarationParser, Delimiter, ParseError, Parser,
    ParserState, QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser,
};

use super::FontFaceRule;
use crate::{
    Location,
    css::{
        parsing::{own_error, reserved_name, short},
        source::Source,
        values::GenericFamily,
    },
};

/// Parses the block of an `@font-face` rule. `None` if it has no
/// `font-family`, or no `src` with a `url()`.
pub(super) fn parse_font_face<'i>(
    location: Location,
    input: &mut Parser<'i>,
    source: &mut Source<'i>,
) -> Option<FontFaceRule> {
    let mut face = FontFace {
        source,
        family: None,
        sources: Vec::new(),
    };
    let mut body = RuleBodyParser::new(input, &mut face);
    while let Some(item) = body.next() {
        let Err((error, text, _)) = item else {
            continue;
        };
        let message = own_error(error, |kind| match kind {
            BasicParseErrorKind::AtRuleInvalid => {
                "at-rules are not allowed in `@font-face`".to_owned()
            }
            _ => "expected a descriptor `name: value`".to_owned(),
        });
        let offset = body.parser.source.offset_of(text);
        body.parser.source.warn(offset, &message);
    }
    let family = face.family?;
    if face.sources.is_empty() {
        return None;
    }
    Some(FontFaceRule {
        family,
        sources: face.sources,
        location,
    })
}

/// The parser of the block, for cssparser, and the descriptors so far.
struct FontFace<'s, 'i> {
    source: &'s mut Source<'i>,
    family: Option<String>,
    sources: Vec<String>,
}

/// Valid descriptors that are not supported.
const UNSUPPORTED_DESCRIPTORS: &[&str] = &[
    "ascent-override",
    "descent-override",
    "font-display",
    "font-feature-settings",
    "font-stretch",
    "font-style",
    "font-variation-settings",
    "font-weight",
    "line-gap-override",
    "size-adjust",
    "unicode-range",
];

impl<'i> DeclarationParser<'i> for FontFace<'_, 'i> {
    type Declaration = ();
    type Error = String;

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        _start: &ParserState,
    ) -> Result<(), ParseError<String>> {
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "font-family" => {
                let family = parse_family(input)
                    .ok_or_else(|| ParseError::custom("invalid value for `font-family`"))?;
                self.family = Some(family);
            }
            "src" => self.sources = parse_sources(input, self.source),
            _ if UNSUPPORTED_DESCRIPTORS.contains(&name.as_str()) => {
                return Err(ParseError::custom(format!(
                    "the descriptor `{name}` is not supported in `@font-face`"
                )));
            }
            _ => {
                return Err(ParseError::custom(format!(
                    "unknown descriptor `{}` in `@font-face`",
                    short(&name)
                )));
            }
        }
        Ok(())
    }
}

impl<'i> AtRuleParser<'i> for FontFace<'_, 'i> {
    type Prelude = ();
    type AtRule = ();
    type Error = String;
}

impl<'i> QualifiedRuleParser<'i> for FontFace<'_, 'i> {
    type Prelude = ();
    type QualifiedRule = ();
    type Error = String;
}

impl<'i> RuleBodyItemParser<'i, (), String> for FontFace<'_, 'i> {
    fn parse_declarations(&self) -> bool {
        true
    }

    fn parse_qualified(&self) -> bool {
        false
    }
}

/// Parses a family name: a string, or names separated by whitespace. The names
/// must not start with a generic family, and a CSS-wide keyword must not stand
/// alone.
fn parse_family(input: &mut Parser) -> Option<String> {
    if let Ok(name) = input.try_parse(|input| input.expect_string_cloned()) {
        return input.is_exhausted().then(|| name.to_string());
    }
    let mut words = Vec::new();
    while let Ok(word) = input.try_parse(|input| input.expect_ident_cloned()) {
        words.push(word.to_string());
    }
    let generic = |word: &str| {
        GenericFamily::from_ident(word).is_ok() || word.eq_ignore_ascii_case("-webkit-body")
    };
    match words.as_slice() {
        [] => None,
        [first, ..] if generic(first) => None,
        [only] if reserved_name(only) => None,
        _ => input.is_exhausted().then(|| words.join(" ")),
    }
}

/// Parses the entries of `src` and returns the URLs of those that are `url()`.
/// The others are left out with a diagnostic.
fn parse_sources<'i>(input: &mut Parser<'i>, source: &mut Source<'i>) -> Vec<String> {
    let mut urls = Vec::new();
    loop {
        input.skip_whitespace();
        let offset = input.position().byte_index();
        match input.parse_until_before(Delimiter::Comma, parse_source) {
            Ok(url) => urls.push(url),
            Err(error) => source.warn(offset, own_error(error, |_| INVALID_SOURCE)),
        }
        if input.next().is_err() {
            return urls;
        }
    }
}

const INVALID_SOURCE: &str = "invalid entry in `src`: it is left out";

/// Parses an entry of `src`: a `url()`, optionally followed by `format()` and
/// `tech()`, which are ignored.
fn parse_source(input: &mut Parser) -> Result<String, ParseError<&'static str>> {
    if input
        .try_parse(|input| input.expect_function_matching("local"))
        .is_ok()
    {
        return Err(ParseError::custom(
            "`local()` fonts are not supported: the entry is left out",
        ));
    }
    let url = input.expect_url()?.to_string();
    while !input.is_exhausted() {
        let hint = input.expect_function()?;
        if !hint.eq_ignore_ascii_case("format") && !hint.eq_ignore_ascii_case("tech") {
            return Err(ParseError::custom(INVALID_SOURCE));
        }
        input.parse_nested_block(|input| {
            while input.next().is_ok() {}
            Ok::<_, ParseError<&str>>(())
        })?;
    }
    Ok(url)
}
