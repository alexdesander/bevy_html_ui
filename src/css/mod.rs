//! CSS: stylesheets, selectors, media queries and declarations.
//!
//! - [`Stylesheet`] holds the rules of a sheet, and [`expand_sheets`] loads
//!   the sheets that it imports.
//! - [`SelectorList`] matches elements of a [`Dom`](crate::Dom).
//! - [`MediaQueryList`] matches a viewport.
//! - [`Declaration`]s, from a rule or a `style` attribute, are parsed into
//!   typed [`PropertyValue`]s, with shorthands expanded into longhands.
//!
//! Errors recover as the CSS syntax standard says. A declaration with an
//! unknown property, an invalid value or a value that is not supported is left
//! out with a [`Diagnostic`](crate::Diagnostic) at its line and column. The
//! declarations around it are kept. The same goes for a rule and the rules
//! around it.

mod declaration;
mod media;
pub mod motion;
mod parsing;
mod properties;
mod selector;
mod shorthands;
mod source;
mod stylesheet;
pub mod values;

pub use {
    declaration::{
        CssWide, Declaration, DeclarationBlock, Declared, parse_declarations, parse_shorthand,
        parse_value,
    },
    media::MediaQueryList,
    properties::{PropertyId, PropertyValue},
    selector::{PseudoElement, Selector, SelectorFeatures, SelectorList, Specificity},
    shorthands::Shorthand,
    stylesheet::{
        FontFaceRule, ImportRule, Keyframe, KeyframesRule, LoadedSheet, MediaRule, Rule,
        SheetEntry, SheetLoader, StyleRule, Stylesheet, expand_sheets,
    },
    values::{Cursor, PointerEvents},
};

pub(crate) use {
    declaration::css_wide,
    parsing::nested_or,
    selector::{Bucket, CompoundPosition, StatePositions},
    stylesheet::user_agent_sheet,
};
