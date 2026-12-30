//! Declarations, as a `style` attribute or the block of a rule holds them.
//!
//! - `block` parses a list of declarations and recovers from errors in it.
//! - `value_text` finds where a declaration's value ends, and whether it is
//!   `!important` or uses `var()`.

mod block;
#[cfg(test)]
mod tests;
mod value_text;

use std::{ops::Range, sync::Arc};

use cssparser::Parser;

pub(super) use block::{NestedStartingStyle, parse_declaration_list};

use super::{
    parsing::{Fail, parser, short},
    properties::{PropertyId, PropertyValue},
    shorthands::Shorthand,
    source::{Source, too_long},
};
use crate::{Diagnostic, Location, limits::MAX_CSS_BYTES};

/// One longhand declaration.
#[derive(Clone, PartialEq, Debug)]
pub struct Declaration {
    /// The bytes from the declaration's name to the end of its value. All
    /// longhands of a shorthand have the same span.
    pub(crate) span: Range<u32>,
    /// The longhand it sets.
    pub property: PropertyId,
    /// What it sets the longhand to.
    pub value: Declared,
    /// Whether it was marked `!important`.
    pub important: bool,
}

/// What a declaration sets its property to.
#[derive(Clone, PartialEq, Debug)]
pub enum Declared {
    /// A parsed value.
    Value(PropertyValue),
    /// `inherit`, `initial` or `unset`.
    Keyword(CssWide),
    /// A value that uses `var()`, kept as written until substitution.
    ///
    /// After substitution the text is parsed with [`parse_shorthand`] if a
    /// shorthand set the longhand, otherwise with [`parse_value`].
    WithVariables {
        /// The value as written, which is the shorthand's if there is one.
        text: Arc<str>,
        /// The shorthand that set the longhand, if one did.
        shorthand: Option<Shorthand>,
        /// Where the declaration starts, for the diagnostics of substitution.
        location: Location,
    },
    /// The value of a custom property.
    Custom {
        /// The tokens as written, without the surrounding whitespace and
        /// `!important`.
        text: Arc<str>,
        /// Where the declaration starts, for the diagnostics of substitution.
        location: Location,
    },
}

impl Declared {
    /// Whether it records where the declaration starts. Only values that can
    /// turn out invalid at computed-value time, or that name image files, do.
    fn holds_location(&self) -> bool {
        match self {
            Declared::WithVariables { .. } | Declared::Custom { .. } => true,
            Declared::Value(value) => value.names_files(),
            Declared::Keyword(_) => false,
        }
    }

    /// Sets where the declaration starts, if the value records that.
    fn set_location(&mut self, start: Location) {
        match self {
            Declared::WithVariables { location, .. } | Declared::Custom { location, .. } => {
                *location = start;
            }
            Declared::Value(value) => value.name_files(None, Some(start)),
            Declared::Keyword(_) => {}
        }
    }
}

/// The keywords every property takes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CssWide {
    /// The parent's computed value.
    Inherit,
    /// The property's initial value.
    Initial,
    /// `inherit` for an inherited property, `initial` for the others.
    Unset,
}

/// Declarations in source order, shorthands expanded into their longhands.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct DeclarationBlock {
    /// The longhand declarations, in source order.
    pub declarations: Vec<Declaration>,
}

/// Parses a list of declarations, as a `style` attribute holds it.
///
/// `start` is where `input` starts in its file. At most
/// [`MAX_DIAGNOSTICS`](crate::limits::MAX_DIAGNOSTICS) diagnostics come back.
pub fn parse_declarations(input: &str, start: Location) -> (DeclarationBlock, Vec<Diagnostic>) {
    let mut source = Source::new(input, start);
    if input.len() > MAX_CSS_BYTES {
        source.warn(0, &too_long());
        return (DeclarationBlock::default(), source.into_diagnostics());
    }
    let block = parse_declaration_list(&mut parser(input), &mut source, None);
    (block, source.into_diagnostics())
}

/// Parses the value of a longhand, as written after the colon without
/// `!important`.
///
/// A CSS-wide keyword or `var()` is an error here.
pub fn parse_value(property: &PropertyId, input: &str) -> Result<PropertyValue, Diagnostic> {
    within_limit(input)?;
    let parse = property.parser().ok_or_else(|| Diagnostic {
        location: Location::START,
        message: format!(
            "custom property `{}` has no typed value",
            short(property.name())
        ),
    })?;
    entirely(input, parse).map_err(|fail| value_error(property.name(), fail))
}

/// Parses the value of a shorthand into its longhands' values, in the order
/// of [`Shorthand::longhands`].
pub fn parse_shorthand(
    shorthand: Shorthand,
    input: &str,
) -> Result<Vec<(PropertyId, PropertyValue)>, Diagnostic> {
    within_limit(input)?;
    let values = entirely(input, shorthand.expander())
        .map_err(|fail| value_error(shorthand.name(), fail))?;
    Ok(shorthand.longhands().iter().cloned().zip(values).collect())
}

/// The keyword if `text` is nothing but a CSS-wide keyword.
pub(crate) fn css_wide(text: &str) -> Result<Option<CssWide>, Fail> {
    let mut parser = Parser::new(text);
    let Ok(ident) = parser.expect_ident_cloned() else {
        return Ok(None);
    };
    if !parser.is_exhausted() {
        return Ok(None);
    }
    let keyword = match () {
        () if ident.eq_ignore_ascii_case("inherit") => CssWide::Inherit,
        () if ident.eq_ignore_ascii_case("initial") => CssWide::Initial,
        () if ident.eq_ignore_ascii_case("unset") => CssWide::Unset,
        () if ident.eq_ignore_ascii_case("revert")
            || ident.eq_ignore_ascii_case("revert-layer") =>
        {
            return Err(Fail::unsupported_keyword(&ident));
        }
        () => return Ok(None),
    };
    Ok(Some(keyword))
}

fn within_limit(input: &str) -> Result<(), Diagnostic> {
    if input.len() > MAX_CSS_BYTES {
        return Err(Diagnostic {
            location: Location::START,
            message: too_long(),
        });
    }
    Ok(())
}

/// Runs `parse` over `input`, which it must consume whole.
fn entirely<T>(input: &str, parse: fn(&mut Parser) -> Result<T, Fail>) -> Result<T, Fail> {
    let mut parser = parser(input);
    let value = parse(&mut parser)?;
    parser.expect_exhausted()?;
    Ok(value)
}

fn value_error(name: &str, fail: Fail) -> Diagnostic {
    Diagnostic {
        location: Location::START,
        message: fail_message(name, fail),
    }
}

fn fail_message(name: &str, fail: Fail) -> String {
    match fail {
        Fail::Invalid => format!("invalid value for `{}`", short(name)),
        Fail::Unsupported(what) => format!("{what} is not supported in `{}`", short(name)),
    }
}
