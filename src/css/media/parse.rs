//! Parses media queries.

use cssparser::{
    BasicParseErrorKind, CowRcStr, Delimiter, ParseError, ParseErrorKind, Parser, Token,
};

use super::{Axis, Comparison, Condition, MediaLength, MediaQuery, MediaQueryList, Unit};
use crate::{
    css::{
        parsing::{keyword, one_of},
        source::Source,
    },
    limits::MAX_CSS_NESTING,
};

/// Parses queries up to the end of `input`, which runs over the text of
/// `source`. Each query that breaks the grammar gives a diagnostic.
pub(in crate::css) fn parse_list<'i>(
    input: &mut Parser<'i>,
    source: &mut Source<'i>,
) -> MediaQueryList {
    let mut queries = Vec::new();
    input.skip_whitespace();
    if input.is_exhausted() {
        return MediaQueryList { queries };
    }
    loop {
        input.skip_whitespace();
        let offset = input.position().byte_index();
        let mut too_deep = false;
        let query = input.parse_until_before(Delimiter::Comma, |input| {
            parse_query(input, &mut too_deep).map_err(|()| ParseError::<()>::custom(()))
        });
        let query = match query {
            _ if too_deep => {
                let message = format!(
                    "a media query nests deeper than {MAX_CSS_NESTING} levels: it never matches"
                );
                source.warn(offset, &message);
                MediaQuery::Invalid
            }
            Ok(query) => query,
            Err(_) => {
                source.warn(offset, "invalid media query: it never matches");
                MediaQuery::Invalid
            }
        };
        queries.push(query);
        if input.next().is_err() {
            return MediaQueryList { queries };
        }
    }
}

/// Parses one query: a condition, or a media type that a condition may follow.
///
/// This and the functions it calls set `too_deep` if parentheses nest deeper
/// than [`MAX_CSS_NESTING`]. The query is then invalid, whatever they return.
fn parse_query(input: &mut Parser, too_deep: &mut bool) -> Result<MediaQuery, ()> {
    let start = input.state();
    let query = if let Some(MediaType { negated, name }) = parse_media_type(input)? {
        let condition = if input.is_exhausted() {
            None
        } else {
            input.expect_ident_matching("and").map_err(|_| ())?;
            Some(parse_condition(input, false, too_deep)?)
        };
        MediaQuery::Valid {
            negated,
            screen: one_of(&name, &["all", "screen"]),
            condition,
        }
    } else {
        input.reset(&start);
        MediaQuery::Valid {
            negated: false,
            screen: true,
            condition: Some(parse_condition(input, true, too_deep)?),
        }
    };
    input.expect_exhausted().map_err(|_| ())?;
    Ok(query)
}

/// A media type, and whether a `not` comes before it.
struct MediaType<'i> {
    negated: bool,
    name: CowRcStr<'i>,
}

/// Parses `screen`, `not screen` or `only screen`, with any name. Returns
/// `None` if the query is a condition instead. Some of it may be taken then.
fn parse_media_type<'i>(input: &mut Parser<'i>) -> Result<Option<MediaType<'i>>, ()> {
    let Ok(word) = input.expect_ident_cloned() else {
        return Ok(None);
    };
    let negated = word.eq_ignore_ascii_case("not");
    let name = if negated || word.eq_ignore_ascii_case("only") {
        match input.expect_ident_cloned() {
            Ok(name) => name,
            // `not (width > 1px)` is a condition.
            Err(_) if negated => return Ok(None),
            Err(_) => return Err(()),
        }
    } else {
        word
    };
    if one_of(&name, &["not", "and", "or", "only", "layer"]) {
        return Err(());
    }
    Ok(Some(MediaType { negated, name }))
}

/// Parses `not (…)`, or one or more `(…)` joined by `and`. If `or` is set, they
/// may also be joined by `or`.
fn parse_condition(input: &mut Parser, or: bool, too_deep: &mut bool) -> Result<Condition, ()> {
    if keyword(input, "not") {
        return Ok(Condition::Not(Box::new(parse_in_parens(input, too_deep)?)));
    }
    let first = parse_in_parens(input, too_deep)?;
    let state = input.state();
    let joiner = match input.next() {
        Ok(Token::Ident(word)) if word.eq_ignore_ascii_case("and") => "and",
        Ok(Token::Ident(word)) if or && word.eq_ignore_ascii_case("or") => "or",
        _ => {
            input.reset(&state);
            return Ok(first);
        }
    };
    let mut all = vec![first, parse_in_parens(input, too_deep)?];
    while keyword(input, joiner) {
        all.push(parse_in_parens(input, too_deep)?);
    }
    Ok(if joiner == "and" {
        Condition::And(all)
    } else {
        Condition::Or(all)
    })
}

/// Parses `( condition )` or `( feature )`. Any other block or function is
/// unknown.
fn parse_in_parens(input: &mut Parser, too_deep: &mut bool) -> Result<Condition, ()> {
    let nested = match input.next() {
        Ok(Token::ParenthesisBlock) => true,
        Ok(Token::Function(_)) => false,
        _ => return Err(()),
    };
    input
        .parse_nested_block(|input| {
            if nested {
                let condition = input.try_parse(|input| {
                    let condition = parse_condition(input, true, too_deep)?;
                    input.expect_exhausted().map_err(|_| ())?;
                    Ok::<_, ()>(condition)
                });
                if let Ok(condition) = condition {
                    return Ok(condition);
                }
                if let Ok(feature) = input.try_parse(parse_feature) {
                    return Ok(feature);
                }
            }
            while input.next().is_ok() {}
            Ok::<_, ParseError<()>>(Condition::Unknown)
        })
        .map_err(|error| {
            if error.kind == ParseErrorKind::Basic(BasicParseErrorKind::TooManyNestedBlocks) {
                *too_deep = true;
            }
        })
}

/// Parses `name`, `name: value` or a range such as `400px <= width < 800px`, up
/// to the end of `input`. A feature other than `width` and `height` is unknown.
fn parse_feature(input: &mut Parser) -> Result<Condition, ()> {
    match input.try_parse(|input| input.expect_ident_cloned()) {
        Ok(name) => parse_named_feature(&name.to_ascii_lowercase(), input),
        Err(_) => parse_range(input),
    }
}

/// Parses what follows the name of a feature: nothing, `: value`, or a
/// comparison and a value.
fn parse_named_feature(name: &str, input: &mut Parser) -> Result<Condition, ()> {
    if input.is_exhausted() {
        // `(width)` holds for any width but zero.
        let zero = Some(MediaLength::ZERO);
        return Ok(compare(axis(name), Comparison::Greater, zero));
    }
    let (name, comparison) = if input.try_parse(Parser::expect_colon).is_ok() {
        match name.split_at_checked(4) {
            Some(("min-", name)) => (name, Comparison::GreaterOrEqual),
            Some(("max-", name)) => (name, Comparison::LessOrEqual),
            _ => (name, Comparison::Equal),
        }
    } else {
        (name, parse_comparison(input)?)
    };
    let value = parse_length(input);
    input.expect_exhausted().map_err(|_| ())?;
    Ok(compare(axis(name), comparison, value))
}

/// Parses `value < name` or `value < name < value`. The two comparisons of the
/// second form must point the same way.
fn parse_range(input: &mut Parser) -> Result<Condition, ()> {
    let low = parse_length(input);
    let first = parse_comparison(input)?;
    let name = input.expect_ident_cloned().map_err(|_| ())?;
    let axis = axis(&name.to_ascii_lowercase());
    let from_low = compare(axis, first.flipped(), low);
    if input.is_exhausted() {
        return Ok(from_low);
    }
    let second = parse_comparison(input)?;
    if !same_way(first, second) {
        return Err(());
    }
    let to_high = compare(axis, second, parse_length(input));
    input.expect_exhausted().map_err(|_| ())?;
    if from_low == Condition::Unknown || to_high == Condition::Unknown {
        return Ok(Condition::Unknown);
    }
    Ok(Condition::And(vec![from_low, to_high]))
}

/// Compares a feature with a value. This is unknown if either is `None`.
fn compare(axis: Option<Axis>, comparison: Comparison, value: Option<MediaLength>) -> Condition {
    match (axis, value) {
        (Some(axis), Some(value)) => Condition::Compare(axis, comparison, value),
        _ => Condition::Unknown,
    }
}

/// The feature `name`, or `None` if it is not understood.
fn axis(name: &str) -> Option<Axis> {
    match name {
        "width" => Some(Axis::Width),
        "height" => Some(Axis::Height),
        _ => None,
    }
}

fn same_way(a: Comparison, b: Comparison) -> bool {
    use Comparison::{Greater, GreaterOrEqual, Less, LessOrEqual};
    matches!(
        (a, b),
        (Less | LessOrEqual, Less | LessOrEqual)
            | (Greater | GreaterOrEqual, Greater | GreaterOrEqual)
    )
}

/// Parses `<`, `<=`, `>`, `>=` or `=`. Nothing may be between the two
/// characters.
fn parse_comparison(input: &mut Parser) -> Result<Comparison, ()> {
    let first = match input.next() {
        Ok(Token::Delim(char @ ('<' | '>' | '='))) => *char,
        _ => return Err(()),
    };
    if first != '=' {
        let state = input.state();
        if let Ok(Token::Delim('=')) = input.next_including_whitespace() {
            return Ok(if first == '<' {
                Comparison::LessOrEqual
            } else {
                Comparison::GreaterOrEqual
            });
        }
        input.reset(&state);
    }
    Ok(match first {
        '<' => Comparison::Less,
        '>' => Comparison::Greater,
        _ => Comparison::Equal,
    })
}

/// Takes the next token, whatever it is. Returns `None` if it is not a length
/// that is understood.
fn parse_length(input: &mut Parser) -> Option<MediaLength> {
    let token = input.next().ok()?.clone();
    let (value, unit) = match token {
        Token::Number { value: 0.0, .. } => (0.0, "px".into()),
        Token::Dimension { value, unit, .. } => (value, unit),
        _ => return None,
    };
    let (scale, unit) = match unit.to_ascii_lowercase().as_str() {
        "px" => (1.0, Unit::Px),
        "em" | "rem" => (1.0, Unit::Em),
        "vw" => (1.0, Unit::Vw),
        "vh" => (1.0, Unit::Vh),
        "vmin" => (1.0, Unit::Vmin),
        "vmax" => (1.0, Unit::Vmax),
        "in" => (96.0, Unit::Px),
        "cm" => (96.0 / 2.54, Unit::Px),
        "mm" => (96.0 / 25.4, Unit::Px),
        "q" => (96.0 / 101.6, Unit::Px),
        "pt" => (96.0 / 72.0, Unit::Px),
        "pc" => (16.0, Unit::Px),
        _ => return None,
    };
    Some(MediaLength {
        value: value * scale,
        unit,
    })
}
