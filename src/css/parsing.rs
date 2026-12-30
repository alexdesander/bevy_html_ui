//! What all CSS parsers share: the error type of values, and small helpers on
//! top of `cssparser`.

use cssparser::{
    BasicParseError, BasicParseErrorKind, Delimiters, ParseError, ParseErrorKind, Parser,
};

use crate::limits::MAX_CSS_NESTING;

/// Why a value did not parse.
#[derive(Debug)]
pub(crate) enum Fail {
    /// The value is not valid CSS for its property.
    Invalid,
    /// The value is valid CSS that is not supported here. The phrase names the
    /// unsupported part, such as "`grid`" or "the unit `pt`".
    Unsupported(String),
}

impl Fail {
    pub(crate) fn unsupported_keyword(ident: &str) -> Fail {
        Fail::Unsupported(format!("`{}`", short(ident)))
    }

    pub(crate) fn unsupported_function(name: &str) -> Fail {
        Fail::Unsupported(format!("`{}()`", short(name)))
    }

    /// A list holds more than `most` of `what`.
    pub(crate) fn too_many(most: usize, what: &str) -> Fail {
        Fail::Unsupported(format!("a list of more than {most} {what}"))
    }
}

impl From<BasicParseError> for Fail {
    fn from(_: BasicParseError) -> Fail {
        Fail::Invalid
    }
}

/// A parser over `text` that refuses blocks nested deeper than
/// [`MAX_CSS_NESTING`].
pub(super) fn parser(text: &str) -> Parser<'_> {
    let mut parser = Parser::new(text);
    parser.set_nested_block_limit(MAX_CSS_NESTING);
    parser
}

/// `text` cut to 32 characters, so that messages stay small whatever the
/// input.
pub(crate) fn short(text: &str) -> &str {
    match text.char_indices().nth(32) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

/// Whether `name` is one of `names`, ignoring ASCII case.
pub(crate) fn one_of(name: &str, names: &[&str]) -> bool {
    names.iter().any(|known| name.eq_ignore_ascii_case(known))
}

/// Whether `ident` may not be used as a name: it is a CSS-wide keyword or
/// `default`.
pub(crate) fn reserved_name(ident: &str) -> bool {
    one_of(
        ident,
        &[
            "initial",
            "inherit",
            "unset",
            "revert",
            "revert-layer",
            "default",
        ],
    )
}

/// Takes the identifier `name` if it comes next.
pub(crate) fn keyword(input: &mut Parser, name: &str) -> bool {
    input
        .try_parse(|input| input.expect_ident_matching(name))
        .is_ok()
}

/// Takes a comma if one comes next.
pub(crate) fn comma(input: &mut Parser) -> bool {
    input.try_parse(|input| input.expect_comma()).is_ok()
}

/// Takes a `/` if one comes next.
pub(crate) fn slash(input: &mut Parser) -> bool {
    input.try_parse(|input| input.expect_delim('/')).is_ok()
}

/// Skips everything up to and including the next `delimiter`.
pub(super) fn skip_past(input: &mut Parser, delimiter: Delimiters) {
    let _ = input.parse_until_after(delimiter, |_| Ok::<(), ParseError<()>>(()));
}

/// Runs `parse`, unless the next token is one of the `unsupported` keywords,
/// which fails as such.
pub(crate) fn keyword_or<T>(
    input: &mut Parser,
    unsupported: &[&str],
    parse: impl FnOnce(&mut Parser) -> Result<T, Fail>,
) -> Result<T, Fail> {
    let state = input.state();
    if let Ok(ident) = input.expect_ident()
        && one_of(ident, unsupported)
    {
        return Err(Fail::unsupported_keyword(ident));
    }
    input.reset(&state);
    parse(input)
}

/// The value of `parse` if it parses. An unsupported value is still an error.
pub(crate) fn optional<T>(
    input: &mut Parser,
    parse: impl FnOnce(&mut Parser) -> Result<T, Fail>,
) -> Result<Option<T>, Fail> {
    match input.try_parse(parse) {
        Ok(value) => Ok(Some(value)),
        Err(Fail::Invalid) => Ok(None),
        Err(unsupported) => Err(unsupported),
    }
}

/// Runs `parse` on the block or function whose opening token `input` just
/// returned.
pub(crate) fn nested<'i, T>(
    input: &mut Parser<'i>,
    parse: impl FnOnce(&mut Parser<'i>) -> Result<T, Fail>,
) -> Result<T, Fail> {
    nested_or(input, parse, |_| Fail::Invalid)
}

/// [`nested`] for any type of error: `basic` makes one out of an error of
/// cssparser itself, such as tokens left over at the end of the block.
pub(crate) fn nested_or<'i, T, E>(
    input: &mut Parser<'i>,
    parse: impl FnOnce(&mut Parser<'i>) -> Result<T, E>,
    basic: impl FnOnce(BasicParseErrorKind) -> E,
) -> Result<T, E> {
    input
        .parse_nested_block(|input| parse(input).map_err(ParseError::custom))
        .map_err(|error| own_error(error, basic))
}

/// The error of our own in `error`, or what `basic` makes out of cssparser's.
pub(super) fn own_error<E>(
    error: ParseError<E>,
    basic: impl FnOnce(BasicParseErrorKind) -> E,
) -> E {
    match error.kind {
        ParseErrorKind::Custom(error) => error,
        ParseErrorKind::Basic(kind) => basic(kind),
    }
}

/// One to `most` values that `parse` takes, separated by commas. `what` names
/// them in the message about a longer list.
pub(crate) fn comma_list<T>(
    input: &mut Parser,
    most: usize,
    what: &str,
    parse: impl Fn(&mut Parser) -> Result<T, Fail>,
) -> Result<Vec<T>, Fail> {
    let mut values = vec![parse(input)?];
    while comma(input) {
        if values.len() >= most {
            return Err(Fail::too_many(most, what));
        }
        values.push(parse(input)?);
    }
    Ok(values)
}

/// One to four values for the top, right, bottom and left sides, or for the
/// corners clockwise from the top left. A missing value is that of the
/// opposite side.
pub(super) fn four_sides<T: Clone>(
    input: &mut Parser,
    parse: impl Fn(&mut Parser) -> Result<T, Fail>,
) -> Result<[T; 4], Fail> {
    let mut values = vec![parse(input)?];
    while values.len() < 4 {
        match optional(input, &parse)? {
            Some(value) => values.push(value),
            None => break,
        }
    }
    let order = match values.len() {
        1 => [0, 0, 0, 0],
        2 => [0, 1, 0, 1],
        3 => [0, 1, 2, 1],
        _ => [0, 1, 2, 3],
    };
    Ok(order.map(|index| values[index].clone()))
}
