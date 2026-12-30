//! Stylesheets: the rules of a sheet, and the sheets of a document with the
//! ones they import.
//!
//! - `parse` parses style rules and at-rules, and recovers from errors in
//!   them. `keyframes` and `font_face` parse the blocks of these at-rules.
//! - `imports` puts the sheets of a document in cascade order.
//! - `ua.css` is the default stylesheet.

mod font_face;
mod imports;
mod keyframes;
mod parse;
#[cfg(test)]
mod tests;

use std::sync::{Arc, LazyLock};

use smol_str::SmolStr;

pub use imports::{LoadedSheet, SheetEntry, SheetLoader, expand_sheets};

use super::{
    declaration::DeclarationBlock,
    media::MediaQueryList,
    motion::Easing,
    selector::SelectorList,
    source::{Source, too_long},
};
use crate::{Diagnostic, Location, diagnostic::bom, limits::MAX_CSS_BYTES};

/// A parsed stylesheet: its rules in source order.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Stylesheet {
    /// The rules that parsed, in source order.
    pub rules: Vec<Rule>,
}

/// One rule of a stylesheet.
#[derive(Clone, PartialEq, Debug)]
pub enum Rule {
    /// `selectors { declarations }`.
    Style(StyleRule),
    /// `@media`.
    Media(MediaRule),
    /// `@import`.
    Import(ImportRule),
    /// `@font-face`.
    FontFace(FontFaceRule),
    /// `@keyframes`.
    Keyframes(KeyframesRule),
    /// `@starting-style { rules }`.
    ///
    /// Its style rules only give the style that an element transitions from
    /// when it newly gets a box. The `@keyframes` and `@font-face` in it apply
    /// as they do elsewhere. A `@starting-style` nested in a style rule holds a
    /// style rule with the same selectors.
    StartingStyle(Vec<Rule>),
}

/// `selectors { declarations }`.
#[derive(Clone, PartialEq, Debug)]
pub struct StyleRule {
    /// The text of the whole sheet, which all its rules share. Tools that
    /// inspect a rule show parts of it.
    pub(crate) source: Arc<str>,
    /// The elements it applies to.
    pub selectors: SelectorList,
    /// What it sets on them.
    pub declarations: DeclarationBlock,
    /// Where the selectors start.
    pub location: Location,
}

/// `@media query { rules }`.
#[derive(Clone, PartialEq, Debug)]
pub struct MediaRule {
    /// Where the rules apply.
    pub query: MediaQueryList,
    /// The rules inside it, in source order.
    pub rules: Vec<Rule>,
}

/// `@import url query;`: the sheet at `url` applies where `query` matches.
#[derive(Clone, PartialEq, Debug)]
pub struct ImportRule {
    /// The URL as written, which is relative to the importing sheet.
    pub url: String,
    /// Where the imported sheet applies. An empty list means everywhere.
    pub query: MediaQueryList,
    /// Where the rule starts.
    pub location: Location,
}

/// `@font-face { font-family: …; src: … }`.
#[derive(Clone, PartialEq, Debug)]
pub struct FontFaceRule {
    /// The name that `font-family` gives the font by.
    pub family: String,
    /// The URLs of the `url()` sources, in order.
    pub sources: Vec<String>,
    /// Where the rule starts.
    pub location: Location,
}

/// `@keyframes name { keyframes }`.
#[derive(Clone, PartialEq, Debug)]
pub struct KeyframesRule {
    /// The name that `animation-name` gives it by, as written.
    pub name: SmolStr,
    /// The keyframes in source order. They are not sorted by offset, and those
    /// with the same offset are not merged.
    pub frames: Vec<Keyframe>,
    /// Where the rule starts.
    pub location: Location,
}

/// One keyframe of a `@keyframes` rule.
#[derive(Clone, PartialEq, Debug)]
pub struct Keyframe {
    /// Where it applies: one offset from 0 (`from`) to 1 (`to`) per entry of
    /// its selector.
    pub offsets: Vec<f32>,
    /// The `animation-timing-function` in it, which applies from this keyframe
    /// to the next one.
    pub easing: Option<Easing>,
    /// Whether its `animation-timing-function` is `inherit`. The easing
    /// function is then the first one of the animated element's parent.
    pub inherits_easing: bool,
    /// The declarations that it animates. Those that are `!important` or of a
    /// property that cannot be animated are left out.
    pub declarations: DeclarationBlock,
}

impl Stylesheet {
    /// Parses a stylesheet. `start` is where `source` starts in its file.
    ///
    /// A rule with an invalid selector, an at-rule that is unknown or not
    /// supported, and an `@import` after other rules are left out with a
    /// diagnostic. The rules after them are kept. At most
    /// [`MAX_DIAGNOSTICS`](crate::limits::MAX_DIAGNOSTICS) diagnostics come
    /// back.
    pub fn parse(source: &str, start: Location) -> (Stylesheet, Vec<Diagnostic>) {
        // A byte order mark is not part of the CSS.
        let text = &source[bom(source)..];
        let mut source = Source::new(text, start);
        if text.len() > MAX_CSS_BYTES {
            source.warn(0, &too_long());
            return (Stylesheet::default(), source.into_diagnostics());
        }
        let rules = parse::parse_rules(text, &mut source);
        (Stylesheet { rules }, source.into_diagnostics())
    }
}

/// The default stylesheet, of origin
/// [`UserAgent`](crate::style::Origin::UserAgent).
pub(crate) fn user_agent_sheet() -> &'static Stylesheet {
    static SHEET: LazyLock<Stylesheet> =
        LazyLock::new(|| Stylesheet::parse(include_str!("ua.css"), Location::START).0);
    &SHEET
}
