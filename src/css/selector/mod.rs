//! Selectors, and matching elements against them.
//!
//! - `parse` parses selectors. Valid ones that are not supported, such as
//!   `:has()`, are refused with a message that says so.
//! - `matching` matches elements, and `ancestor_filter` rules most selectors
//!   out before that.
//! - `dependencies` tells which changes of an element can affect a match.

mod ancestor_filter;
mod dependencies;
mod matching;
mod parse;
mod pseudo_element;
mod specificity;
#[cfg(test)]
mod tests;

use std::ops::Range;

use smol_str::SmolStr;

pub(crate) use dependencies::{Bucket, CompoundPosition, StatePositions};
pub(super) use parse::parse_list;
pub use {dependencies::SelectorFeatures, pseudo_element::PseudoElement, specificity::Specificity};

use super::{
    parsing::parser,
    source::{Source, too_long},
};
use crate::{Diagnostic, ElementState, Location, diagnostic::Locator, limits::MAX_CSS_BYTES};

/// A list of selectors separated by commas, as a style rule has it.
#[derive(Clone, PartialEq, Debug)]
pub struct SelectorList(Box<[Selector]>);

/// One complex selector, such as `ul > li.item:first-child`.
#[derive(Clone, PartialEq, Debug)]
pub struct Selector {
    /// The components of the rightmost compound selector, then a combinator,
    /// then the components of the compound on its left, and so on. Matching
    /// goes in this order.
    components: Box<[Component]>,
    /// The bytes of the selector in the text it was parsed from.
    pub(crate) span: Range<u32>,
    specificity: Specificity,
    features: SelectorFeatures,
    pseudo: Option<PseudoElement>,
    /// See [`part_states`](Self::part_states).
    part_states: ElementState,
}

impl SelectorList {
    /// Parses a selector list, as `querySelectorAll` takes it. The location of
    /// the error counts from the start of `input`.
    pub fn parse(input: &str) -> Result<SelectorList, Diagnostic> {
        Self::parse_with_warnings(input).map(|(list, _)| list)
    }

    /// Like [`parse`](Self::parse), and returns a warning for each selector
    /// that was left out of an `:is()` or `:where()`.
    pub fn parse_with_warnings(input: &str) -> Result<(SelectorList, Vec<Diagnostic>), Diagnostic> {
        let error = |offset: usize, message: String| Diagnostic {
            location: Locator::new(input).at(offset),
            message,
        };
        if input.len() > MAX_CSS_BYTES {
            return Err(error(0, too_long()));
        }
        let mut warnings = Vec::new();
        let list = parse_list(&mut parser(input), &mut warnings)
            .map_err(|fail| error(fail.offset, fail.message))?;
        let mut source = Source::new(input, Location::START);
        for warning in warnings {
            source.warn(warning.offset, &warning.message);
        }
        Ok((list, source.into_diagnostics()))
    }

    /// The selectors of the list, in order.
    pub fn selectors(&self) -> &[Selector] {
        &self.0
    }
}

impl Selector {
    /// How specific the selector is.
    pub fn specificity(&self) -> Specificity {
        self.specificity
    }

    /// The pseudo-element that the selector styles, of the elements that match
    /// the rest of the selector.
    pub fn pseudo_element(&self) -> Option<PseudoElement> {
        self.pseudo
    }

    /// The state flags that the scrollbar part must have which the selector
    /// styles. `:hover` and `:active` after the pseudo-element require `HOVER`
    /// and `ACTIVE`.
    pub fn part_states(&self) -> ElementState {
        self.part_states
    }

    /// What the selector depends on besides the element itself.
    pub fn features(&self) -> SelectorFeatures {
        self.features
    }
}

/// A simple selector, or a combinator between two compound selectors.
#[derive(Clone, PartialEq, Debug)]
enum Component {
    Combinator(Combinator),
    /// A tag name in lowercase.
    Type(SmolStr),
    Id(SmolStr),
    Class(SmolStr),
    Attribute(Box<AttributeSelector>),
    Root,
    Empty,
    FirstChild,
    LastChild,
    OnlyChild,
    FirstOfType,
    LastOfType,
    OnlyOfType,
    NthChild(Nth),
    NthLastChild(Nth),
    NthOfType(Nth),
    NthLastOfType(Nth),
    State(ElementState),
    FocusWithin,
    /// `:enabled`: a control that can be disabled and is not.
    Enabled,
    /// `:read-only`: an element without `READ_WRITE`.
    ReadOnly,
    Not(SelectorList),
    /// `:is()` or `:where()`, which differ only in their specificity.
    Is(SelectorList),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Combinator {
    Descendant,
    Child,
    NextSibling,
    LaterSibling,
}

/// `An+B`: the positions `A * n + B` for every `n >= 0`, counted from 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Nth {
    a: i32,
    b: i32,
}

/// `[name]`, or `[name=value]` with one of the operators.
#[derive(Clone, PartialEq, Debug)]
struct AttributeSelector {
    /// In lowercase.
    name: SmolStr,
    /// The operator and the value to compare with. `None` if the attribute only
    /// has to be there.
    test: Option<(AttributeOperator, SmolStr)>,
    case_insensitive: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AttributeOperator {
    /// `=`
    Equal,
    /// `~=`
    Includes,
    /// `|=`
    DashMatch,
    /// `^=`
    Prefix,
    /// `$=`
    Suffix,
    /// `*=`
    Substring,
}
