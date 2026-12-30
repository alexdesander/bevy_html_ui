//! Compound selectors: a type, ids, classes and the other simple selectors with
//! nothing between them.

use cssparser::{Parser, Token};

use super::{
    Component, Parsed, SelectorBuilder, SelectorFeatures, Specificity, attribute::parse_attribute,
    describe, fail, nested,
};
use crate::dom::lowercase;

const NO_NAMESPACES: &str = "namespaces in selectors are not supported";

impl SelectorBuilder<'_> {
    /// Parses a compound selector: a type or `*`, then ids, classes, attributes
    /// and pseudo-classes, and then possibly a pseudo-element, which ends it.
    /// At least one of these must be there.
    pub(super) fn parse_compound(&mut self, input: &mut Parser) -> Parsed<()> {
        self.compounds.push(Vec::new());
        let mut empty = !self.parse_type(input)?;
        while self.pseudo.is_none() && self.parse_simple(input)? {
            empty = false;
        }
        if !empty {
            return Ok(());
        }
        let state = input.state();
        let message = match input.next_including_whitespace() {
            Ok(token) => format!("expected a selector, found {}", describe(token)),
            Err(_) => "expected a selector".to_owned(),
        };
        input.reset(&state);
        fail(input, message)
    }

    /// Takes a type or `*` if one comes next, and returns whether it did.
    fn parse_type(&mut self, input: &mut Parser) -> Parsed<bool> {
        let state = input.state();
        match input.next_including_whitespace() {
            Ok(Token::Ident(name)) => {
                let name = lowercase(name);
                refuse_namespace(input)?;
                self.add(Component::Type(name), Specificity::new(0, 0, 1));
                Ok(true)
            }
            Ok(Token::Delim('*')) => {
                refuse_namespace(input)?;
                Ok(true)
            }
            Ok(Token::Delim('|')) => {
                input.reset(&state);
                fail(input, NO_NAMESPACES)
            }
            _ => {
                input.reset(&state);
                Ok(false)
            }
        }
    }

    /// Takes a simple selector other than a type, or a pseudo-element, if one
    /// comes next. Returns whether it did.
    fn parse_simple(&mut self, input: &mut Parser) -> Parsed<bool> {
        let state = input.state();
        let message = match input.next_including_whitespace() {
            Ok(Token::IDHash(id)) => {
                let id = Component::Id(id.as_ref().into());
                self.add(id, Specificity::new(1, 0, 0));
                return Ok(true);
            }
            Ok(Token::Hash(_)) => "an id selector must be a name",
            Ok(Token::Delim('.')) => {
                if let Ok(Token::Ident(class)) = input.next_including_whitespace() {
                    let class = Component::Class(class.as_ref().into());
                    self.add(class, Specificity::new(0, 1, 0));
                    return Ok(true);
                }
                "`.` must be followed by a class name"
            }
            Ok(Token::SquareBracketBlock) => {
                let attribute = nested(input, parse_attribute)?;
                self.features |= SelectorFeatures::ATTRIBUTES;
                self.add(
                    Component::Attribute(Box::new(attribute)),
                    Specificity::new(0, 1, 0),
                );
                return Ok(true);
            }
            Ok(Token::Colon) => {
                self.parse_pseudo(input, state.position().byte_index())?;
                return Ok(true);
            }
            Ok(Token::Ident(_) | Token::Delim('*')) => {
                "a type selector or `*` must come first in a compound"
            }
            _ => {
                input.reset(&state);
                return Ok(false);
            }
        };
        input.reset(&state);
        fail(input, message)
    }
}

/// Fails if a `|` follows a type or `*`, which would then be a namespace.
fn refuse_namespace(input: &mut Parser) -> Parsed<()> {
    let state = input.state();
    let namespace = matches!(input.next_including_whitespace(), Ok(Token::Delim('|')));
    input.reset(&state);
    if namespace {
        return fail(input, NO_NAMESPACES);
    }
    Ok(())
}
