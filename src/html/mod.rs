//! A strict HTML parser. It gives the element tree that a browser builds,
//! without comments and the doctype. What a browser would repair is an error
//! with its line and column.
//!
//! # What a document looks like
//!
//! - It is `<!DOCTYPE html>`, then `<html>` with a `<head>` and a `<body>`.
//! - Every element has an end tag, except for the void ones: `br`, `hr`,
//!   `img`, `input`, `link` and `meta`.
//! - The head takes `title`, `style`, `link` and `meta`.
//! - The body takes the supported elements. It also takes any element that
//!   HTML does not know, and keeps it as an inline element.
//! - An element that HTML knows and this UI does not support is an error,
//!   because a browser would treat it differently.
//! - A `<script>` in the head or the body is skipped with a warning.
//!
//! # Text
//!
//! White space stays where a browser keeps it. What stands before `<head>`
//! is dropped, and what follows `</body>` joins the last text node of the
//! body.
//!
//! A `&` before a letter, a digit or `#` must start a complete character
//! reference that ends in `;`. It is a number or one of the common names.
//!
//! # How it works
//!
//! The `tokenizer` cuts the source into tags, text and comments. The
//! `tree_builder` makes the tree of them and refuses what a browser would
//! move or close. The names of the elements are in `vocabulary`, and the
//! character references in `entities`.

mod entities;
#[cfg(test)]
mod tests;
mod tokenizer;
mod tree_builder;
mod vocabulary;

use std::{error, fmt};

use smol_str::SmolStr;

use crate::{Diagnostic, Dom, Location, NodeId, limits::MAX_INPUT_BYTES};
use tree_builder::TreeBuilder;
#[cfg(test)]
pub(crate) use vocabulary::{SUPPORTED, is_binding_attribute};

/// A parsed document.
#[derive(Clone)]
pub struct Parsed {
    /// The tree.
    pub dom: Dom,
    /// The stylesheets of `<link rel="stylesheet">` and `<style>`, in
    /// document order.
    pub styles: Vec<StyleSource>,
    /// The text of the first `<title>`, with white space stripped and
    /// collapsed as `document.title` does.
    pub title: Option<String>,
    /// What was skipped or ignored. These are at most
    /// [`MAX_DIAGNOSTICS`](crate::limits::MAX_DIAGNOSTICS).
    pub warnings: Vec<Diagnostic>,
    /// The elements that have a `style` attribute, each with where the
    /// attribute's value starts, in document order.
    pub style_attributes: Vec<(NodeId, Location)>,
    /// The `<img>`s that have a `src` attribute, each with where the
    /// attribute's value starts, in document order.
    pub image_sources: Vec<(NodeId, Location)>,
    /// Where the bindings in `<body>` and its subtree are, in document order.
    ///
    /// Each entry is a text node (`None`) or an attribute (`Some(name)`) that
    /// holds bindings. Its locations are those of every `{{` that opens a
    /// part. A binding attribute has one location, where its value starts.
    /// Binding attributes are `data-if`, `data-for`, `data-show`,
    /// `data-value`, `data-checked`, `data-class-*`, `data-style-*`,
    /// `data-attr-*` and `data-on-*`.
    pub binding_locations: Vec<(NodeId, Option<SmolStr>, Vec<Location>)>,
}

/// A stylesheet that a document names, by a `<link>` or a `<style>`.
///
/// These count, as in Chromium:
///
/// - a `<link>` whose `rel` has the token `stylesheet` but not `alternate`.
///   Its `type` is missing, or its MIME type essence (what stands before any
///   `;`, trimmed) is empty or `text/css` in any case.
/// - a `<style>` whose `type` is missing, empty or `text/css` in any case.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StyleSource {
    /// A stylesheet `<link>`.
    Link {
        /// The `href`, without surrounding white space.
        href: String,
        /// The `media` attribute as written, if there is one.
        media: Option<String>,
        /// Where the tag starts.
        location: Location,
    },
    /// A `<style>` element.
    Inline {
        /// The sheet's text.
        css: String,
        /// The `media` attribute as written, if there is one.
        media: Option<String>,
        /// Where the text starts.
        location: Location,
    },
}

/// Why a document was refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HtmlError {
    /// Where the problem is.
    pub location: Location,
    /// What it is.
    pub message: String,
}

impl fmt::Display for HtmlError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}: {}", self.location, self.message)
    }
}

impl error::Error for HtmlError {}

/// Parses a document.
///
/// # Errors
/// The first place where the source is not strict HTML, uses an unsupported
/// element, or exceeds a limit of [`limits`](crate::limits).
pub fn parse(source: &str) -> Result<Parsed, HtmlError> {
    if source.len() > MAX_INPUT_BYTES {
        return Err(HtmlError {
            location: Location::START,
            message: format!("the document is larger than {MAX_INPUT_BYTES} bytes"),
        });
    }
    TreeBuilder::new(source).run()
}
