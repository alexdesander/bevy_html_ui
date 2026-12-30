//! Parses selectors: lists, and the compounds and combinators of a selector.
//!
//! `compound` parses the simple selectors of a compound, `pseudo` those that
//! start with a `:`, and `attribute` those in `[...]`.

mod attribute;
mod compound;
mod pseudo;

use cssparser::{BasicParseErrorKind, Delimiter, ParseError, Parser, ToCss, Token};

use super::{
    Combinator, Component, PseudoElement, Selector, SelectorFeatures, SelectorList, Specificity,
};
use crate::{
    ElementState,
    css::parsing::{nested_or, own_error, short},
    limits::{MAX_CSS_NESTING, MAX_DIAGNOSTICS, MAX_SELECTOR_COMBINATORS},
};

/// Why a selector was refused.
#[derive(Debug)]
pub(in crate::css) struct Fail {
    /// The byte offset in the input where the problem is.
    pub(in crate::css) offset: usize,
    pub(in crate::css) message: String,
    /// Whether blocks nest too deep. A forgiving list does not forgive this.
    too_deep: bool,
}

type Parsed<T> = Result<T, Fail>;

fn fail<T>(input: &Parser, message: impl Into<String>) -> Parsed<T> {
    fail_at(input.position().byte_index(), message)
}

fn fail_at<T>(offset: usize, message: impl Into<String>) -> Parsed<T> {
    Err(Fail {
        offset,
        message: message.into(),
        too_deep: false,
    })
}

/// The [`Fail`] for an error of cssparser in what starts at `offset`.
fn basic_fail(offset: usize, kind: BasicParseErrorKind) -> Fail {
    let too_deep = matches!(kind, BasicParseErrorKind::TooManyNestedBlocks);
    let message = if too_deep {
        format!("a selector nests deeper than {MAX_CSS_NESTING} levels")
    } else {
        "invalid selector".to_owned()
    };
    Fail {
        offset,
        message,
        too_deep,
    }
}

/// Runs `parse` on the block whose opening token `input` just returned.
fn nested<'i, T>(
    input: &mut Parser<'i>,
    parse: impl FnOnce(&mut Parser<'i>) -> Parsed<T>,
) -> Parsed<T> {
    let offset = input.position().byte_index();
    nested_or(input, parse, |kind| basic_fail(offset, kind))
}

/// Runs `parse` on what comes before the next comma, which stays in `input`.
fn until_comma<'i, T>(
    input: &mut Parser<'i>,
    parse: impl FnOnce(&mut Parser<'i>) -> Parsed<T>,
) -> Parsed<T> {
    let offset = input.position().byte_index();
    input
        .parse_until_before(Delimiter::Comma, |input| {
            parse(input).map_err(ParseError::custom)
        })
        .map_err(|error| own_error(error, |kind| basic_fail(offset, kind)))
}

/// Skips whitespace and comments, and returns where the next token starts.
fn skip_whitespace(input: &mut Parser) -> usize {
    input.skip_whitespace();
    input.position().byte_index()
}

/// Parses a list up to the end of `input`. Every selector in it must be valid.
/// The selectors that are left out of forgiving lists inside it are added to
/// `warnings`.
pub(in crate::css) fn parse_list(
    input: &mut Parser,
    warnings: &mut Vec<Fail>,
) -> Parsed<SelectorList> {
    parse_list_of(input, |input| parse_complex(input, warnings))
}

/// Parses a list of selectors that `parse` takes, up to the end of `input`.
fn parse_list_of(
    input: &mut Parser,
    mut parse: impl FnMut(&mut Parser) -> Parsed<Selector>,
) -> Parsed<SelectorList> {
    let mut selectors = Vec::new();
    loop {
        selectors.push(until_comma(input, &mut parse)?);
        if input.next().is_err() {
            return Ok(SelectorList(selectors.into()));
        }
    }
}

/// Parses the list in an `:is()` or `:where()`, which forgives errors: a
/// selector that is invalid is left out with a warning, and the list may be
/// empty. Only blocks that nest too deep are an error.
fn parse_forgiving_list(input: &mut Parser, warnings: &mut Vec<Fail>) -> Parsed<SelectorList> {
    let mut selectors = Vec::new();
    input.skip_whitespace();
    if input.is_exhausted() {
        return Ok(SelectorList(selectors.into()));
    }
    loop {
        let kept = warnings.len();
        match until_comma(input, |input| parse_inner(input, warnings)) {
            Ok(selector) => selectors.push(selector),
            Err(fail) if fail.too_deep => return Err(fail),
            Err(fail) => {
                // Warnings from inside the selector left out do not count.
                warnings.truncate(kept);
                if warnings.len() <= MAX_DIAGNOSTICS {
                    let message = format!("{}: the selector is left out", fail.message);
                    warnings.push(Fail { message, ..fail });
                }
            }
        }
        if input.next().is_err() {
            return Ok(SelectorList(selectors.into()));
        }
    }
}

/// Parses a complex selector in a pseudo-class, which must not name a
/// pseudo-element.
fn parse_inner(input: &mut Parser, warnings: &mut Vec<Fail>) -> Parsed<Selector> {
    input.skip_whitespace();
    let at = input.position().byte_index();
    let selector = parse_complex(input, warnings)?;
    match selector.pseudo {
        Some(_) => fail_at(at, "a pseudo-class cannot hold pseudo-elements"),
        None => Ok(selector),
    }
}

/// Parses one complex selector, up to the end of `input`.
fn parse_complex(input: &mut Parser, warnings: &mut Vec<Fail>) -> Parsed<Selector> {
    let start = skip_whitespace(input);
    let mut selector = SelectorBuilder {
        compounds: Vec::new(),
        specificity: Specificity::default(),
        features: SelectorFeatures::empty(),
        pseudo: None,
        part_states: ElementState::empty(),
        warnings,
    };
    loop {
        selector.parse_compound(input)?;
        if let Some(pseudo) = selector.pseudo {
            selector.parse_part_states(input, pseudo)?;
            input.skip_whitespace();
            if !input.is_exhausted() {
                return fail(input, "a pseudo-element must come last in a selector");
            }
        }
        let Some(combinator) = parse_combinator(input)? else {
            return Ok(Selector {
                components: selector.compounds.into_iter().rev().flatten().collect(),
                span: start as u32..input.position().byte_index() as u32,
                specificity: selector.specificity,
                features: selector.features,
                pseudo: selector.pseudo,
                part_states: selector.part_states,
            });
        };
        // There is one compound for each combinator so far.
        if selector.compounds.len() > MAX_SELECTOR_COMBINATORS {
            return fail(
                input,
                format!("a selector holds more than {MAX_SELECTOR_COMBINATORS} combinators"),
            );
        }
        selector.end_compound(combinator);
        input.skip_whitespace();
    }
}

/// Parses the combinator after a compound. `None` at the end of `input`.
fn parse_combinator(input: &mut Parser) -> Parsed<Option<Combinator>> {
    let mut whitespace = false;
    loop {
        let state = input.state();
        match input.next_including_whitespace() {
            Err(_) => return Ok(None),
            Ok(Token::WhiteSpace(_)) => whitespace = true,
            Ok(Token::Delim('>')) => return Ok(Some(Combinator::Child)),
            Ok(Token::Delim('+')) => return Ok(Some(Combinator::NextSibling)),
            Ok(Token::Delim('~')) => return Ok(Some(Combinator::LaterSibling)),
            Ok(token) => {
                let unexpected = (!whitespace).then(|| describe(token));
                input.reset(&state);
                return match unexpected {
                    None => Ok(Some(Combinator::Descendant)),
                    Some(token) => fail(input, format!("unexpected {token} in a selector")),
                };
            }
        }
    }
}

/// What a complex selector consists of so far.
struct SelectorBuilder<'w> {
    /// The components of each compound, from left to right. A compound that a
    /// combinator follows starts with it, because in the finished selector the
    /// compounds are in reverse order.
    compounds: Vec<Vec<Component>>,
    specificity: Specificity,
    features: SelectorFeatures,
    pseudo: Option<PseudoElement>,
    part_states: ElementState,
    /// The selectors that were left out of forgiving lists.
    warnings: &'w mut Vec<Fail>,
}

impl SelectorBuilder<'_> {
    /// The components of the compound that is being parsed.
    fn compound(&mut self) -> &mut Vec<Component> {
        self.compounds
            .last_mut()
            .expect("a compound was started before")
    }

    /// Adds a component to the current compound.
    fn add(&mut self, component: Component, specificity: Specificity) {
        self.compound().push(component);
        self.specificity = self.specificity.add(specificity);
    }

    /// Ends the current compound with the combinator that follows it.
    fn end_compound(&mut self, combinator: Combinator) {
        if matches!(
            combinator,
            Combinator::NextSibling | Combinator::LaterSibling
        ) {
            self.features |= SelectorFeatures::SIBLINGS;
        }
        self.compound().insert(0, Component::Combinator(combinator));
    }
}

/// A token as a message names it.
fn describe(token: &Token) -> String {
    match token {
        Token::QuotedString(_) => "a string".to_owned(),
        Token::Number { .. } | Token::Percentage { .. } | Token::Dimension { .. } => {
            "a number".to_owned()
        }
        _ => format!("`{}`", short(&token.to_css_string())),
    }
}
