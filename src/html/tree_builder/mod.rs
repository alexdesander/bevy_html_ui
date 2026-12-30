//! Builds the tree from the tokens. It follows the fixed outline of a
//! document, and refuses what breaks it.
//!
//! `insert` puts elements and text into the tree and records what
//! [`Parsed`] lists of them. `nesting` finds the elements that a browser
//! would not leave where they are written.

mod insert;
mod nesting;

use std::ops::Range;

use smol_str::SmolStr;

use super::{
    HtmlError, Parsed,
    tokenizer::{References, Tag, Token, Tokenizer},
    vocabulary::{KNOWN, SUPPORTED, VOID},
};
use crate::{
    Dom, DomError, NodeId,
    diagnostic::Diagnostics,
    dom::{collapse_whitespace, is_html_whitespace},
    limits::{MAX_DEPTH, MAX_NODES},
};

/// Where the parser is in the outline of a document.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Before the doctype.
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    AfterHead,
    InBody,
    AfterBody,
    AfterHtml,
}

/// An element whose end tag is still to come.
struct Open {
    node: NodeId,
    tag: SmolStr,
    /// Where its start tag starts.
    offset: usize,
}

pub(super) struct TreeBuilder<'a> {
    tokenizer: Tokenizer<'a>,
    /// The result so far, without the warnings.
    parsed: Parsed,
    warnings: Diagnostics,
    mode: Mode,
    /// The open elements, outermost first. `<html>` and `<body>` stay here
    /// after their end tags.
    open: Vec<Open>,
    body: Option<NodeId>,
    /// The last child of the body, if it is a text node that the white space
    /// after `</body>` joins.
    body_tail: Option<NodeId>,
    /// The white space after `</body>`, which goes into the body at the end.
    trailing: String,
}

impl<'a> TreeBuilder<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            tokenizer: Tokenizer::new(source),
            parsed: Parsed {
                dom: Dom::new(),
                styles: Vec::new(),
                title: None,
                warnings: Vec::new(),
                style_attributes: Vec::new(),
                image_sources: Vec::new(),
                binding_locations: Vec::new(),
            },
            warnings: Diagnostics::default(),
            mode: Mode::Initial,
            open: Vec::new(),
            body: None,
            body_tail: None,
            trailing: String::new(),
        }
    }

    /// Parses the whole source.
    pub(super) fn run(mut self) -> Result<Parsed, HtmlError> {
        while let Some(token) = self.tokenizer.next_token()? {
            match token {
                Token::Doctype(offset) => self.doctype(offset)?,
                Token::Comment => {
                    // White space after a comment is a text node of its own.
                    if self.mode == Mode::InBody {
                        self.body_tail = None;
                    }
                }
                Token::Start(tag) => self.start_tag(tag)?,
                Token::End { name, offset } => self.end_tag(&name, offset)?,
                Token::Text(range) => self.text(range)?,
            }
        }
        self.finish()
    }

    fn doctype(&mut self, offset: usize) -> Result<(), HtmlError> {
        if self.mode != Mode::Initial {
            return self.error(offset, "a doctype after the start of the document");
        }
        self.mode = Mode::BeforeHtml;
        Ok(())
    }

    /// Ends the document at the end of the source.
    fn finish(mut self) -> Result<Parsed, HtmlError> {
        let missing = match self.mode {
            Mode::AfterHtml => {
                self.insert_trailing()?;
                self.parsed.dom.clear_dirt();
                self.parsed.warnings = self.warnings.into_vec();
                return Ok(self.parsed);
            }
            Mode::Initial => "missing `<!DOCTYPE html>`".to_owned(),
            Mode::BeforeHtml => "missing `<html>`".to_owned(),
            Mode::BeforeHead => "missing `<head>`".to_owned(),
            Mode::InHead => "missing `</head>`".to_owned(),
            Mode::AfterHead => "missing `<body>`".to_owned(),
            Mode::InBody => self.missing_end_tag(),
            Mode::AfterBody => "missing `</html>`".to_owned(),
        };
        self.error(
            self.tokenizer.source().len(),
            format!("the document ends early: {missing}"),
        )
    }

    /// Refuses the document for a problem at `offset`.
    fn error<T>(&mut self, offset: usize, message: impl Into<String>) -> Result<T, HtmlError> {
        self.tokenizer.error(offset, message)
    }

    /// Refuses the document because the tree refused a change that the
    /// source at `offset` asked for.
    fn dom_error<T>(&mut self, error: DomError, offset: usize) -> Result<T, HtmlError> {
        let message = match error {
            DomError::TooManyNodes => format!("the document has more than {MAX_NODES} nodes"),
            DomError::TooDeep => format!("elements are nested deeper than {MAX_DEPTH} levels"),
            error => error.to_string(),
        };
        self.error(offset, message)
    }

    fn warn(&mut self, offset: usize, message: &str) {
        let location = self.tokenizer.locate(offset);
        self.warnings.push(location, message);
    }
}

/// Start tags.
impl TreeBuilder<'_> {
    fn start_tag(&mut self, tag: Tag) -> Result<(), HtmlError> {
        let name = tag.name.as_str();
        if !SUPPORTED.contains(&name) && KNOWN.binary_search(&name).is_ok() {
            return self.error(tag.offset, format!("`<{name}>` is not supported"));
        }
        if tag.self_closing && !VOID.contains(&name) {
            return self.error(
                tag.offset,
                format!("`<{name}/>` is not a void element, so it needs an end tag: a browser ignores the `/`"),
            );
        }
        let expected = match (self.mode, name) {
            (Mode::BeforeHtml, "html") => return self.enter(tag, Mode::BeforeHead),
            (Mode::BeforeHead, "head") => return self.enter(tag, Mode::InHead),
            (Mode::InHead, "title" | "style" | "link" | "meta" | "script") => {
                return self.head_element(tag);
            }
            (Mode::AfterHead, "body") => {
                self.enter(tag, Mode::InBody)?;
                self.body = self.open.last().map(|open| open.node);
                return Ok(());
            }
            (Mode::InBody, _) => return self.body_element(tag),

            (Mode::Initial, _) => "`<!DOCTYPE html>`",
            (Mode::BeforeHtml, _) => "`<html>`",
            (Mode::BeforeHead, _) => "`<head>`",
            (Mode::InHead, "body") => "`</head>`",
            (Mode::InHead, _) => {
                return self.error(
                    tag.offset,
                    format!(
                        "`<{name}>` is not allowed in `<head>`: a browser would start the body"
                    ),
                );
            }
            (Mode::AfterHead, _) => "`<body>`",
            (Mode::AfterBody, _) => {
                return self.error(tag.offset, "content after `</body>`");
            }
            (Mode::AfterHtml, _) => {
                return self.error(tag.offset, "content after `</html>`");
            }
        };
        self.error(tag.offset, format!("missing {expected} before `<{name}>`"))
    }

    /// Opens `<html>`, `<head>` or `<body>` and goes on in `mode`.
    fn enter(&mut self, tag: Tag, mode: Mode) -> Result<(), HtmlError> {
        let node = self.insert_element(&tag)?;
        self.push_open(node, tag);
        self.mode = mode;
        Ok(())
    }

    fn push_open(&mut self, node: NodeId, tag: Tag) {
        self.open.push(Open {
            node,
            tag: tag.name,
            offset: tag.offset,
        });
    }

    fn head_element(&mut self, tag: Tag) -> Result<(), HtmlError> {
        match tag.name.as_str() {
            "script" => self.skip_script(&tag),
            "title" => {
                let node = self.insert_element(&tag)?;
                let range = self.tokenizer.raw_text("title", tag.offset)?;
                let text = self.tokenizer.decode(range.clone(), References::Decode)?;
                self.insert_text(node, &text, range.start)?;
                if self.parsed.title.is_none() {
                    self.parsed.title = Some(collapse_whitespace(&text));
                }
                Ok(())
            }
            "style" => self.style(&tag),
            _ => self.insert_element(&tag).map(|_| ()),
        }
    }

    fn body_element(&mut self, tag: Tag) -> Result<(), HtmlError> {
        let name = tag.name.as_str();
        match name {
            "html" | "head" | "body" => {
                return self.error(tag.offset, format!("`<{name}>` inside `<body>`"));
            }
            "title" => return self.error(tag.offset, "`<title>` belongs in `<head>`"),
            "script" => {
                self.body_tail = None;
                return self.skip_script(&tag);
            }
            _ => {}
        }
        if let Some(message) = self.misplaced(&tag) {
            return self.error(tag.offset, message);
        }
        self.body_tail = None;
        match name {
            "style" => self.style(&tag),
            "textarea" => self.textarea(&tag),
            _ => {
                let node = self.insert_element(&tag)?;
                if !VOID.contains(&name) {
                    self.push_open(node, tag);
                }
                Ok(())
            }
        }
    }

    fn textarea(&mut self, tag: &Tag) -> Result<(), HtmlError> {
        let node = self.insert_element(tag)?;
        let range = self.tokenizer.raw_text("textarea", tag.offset)?;
        let text = self.tokenizer.decode(range.clone(), References::Decode)?;
        if text.contains("{{") {
            // A binding written with references is not found in the source.
            let raw = &self.tokenizer.source()[range.clone()];
            return self.error(
                range.start + raw.find("{{").unwrap_or(0),
                "bindings inside `<textarea>` are not supported. Use `data-value` instead",
            );
        }
        // As in a browser, a line break right after the start tag is not
        // part of the text.
        let text = text.strip_prefix('\n').unwrap_or(&text);
        self.insert_text(node, text, range.start)?;
        Ok(())
    }

    fn skip_script(&mut self, tag: &Tag) -> Result<(), HtmlError> {
        let range = self.tokenizer.raw_text("script", tag.offset)?;
        // In a browser, a comment changes where the script ends.
        if let Some(comment) = self.tokenizer.source()[range.clone()].find("<!--") {
            return self.error(
                range.start + comment,
                "`<!--` inside `<script>` is not supported",
            );
        }
        self.warn(tag.offset, "`<script>` is not supported and was skipped");
        Ok(())
    }
}

/// End tags.
impl TreeBuilder<'_> {
    fn end_tag(&mut self, name: &str, offset: usize) -> Result<(), HtmlError> {
        if VOID.contains(&name) {
            return self.error(
                offset,
                format!("`</{name}>`: `<{name}>` is a void element and has no end tag"),
            );
        }
        match self.mode {
            Mode::InHead if name == "head" => {
                self.open.pop();
                self.mode = Mode::AfterHead;
                Ok(())
            }
            Mode::InBody => self.end_tag_in_body(name, offset),
            Mode::AfterBody if name == "html" => {
                self.mode = Mode::AfterHtml;
                Ok(())
            }
            Mode::AfterBody => self.error(offset, "content after `</body>`"),
            Mode::AfterHtml => self.error(offset, "content after `</html>`"),
            _ => self.error(offset, format!("unexpected `</{name}>`")),
        }
    }

    fn end_tag_in_body(&mut self, name: &str, offset: usize) -> Result<(), HtmlError> {
        if self.open.last().is_some_and(|open| open.tag == name) {
            if name == "body" {
                self.mode = Mode::AfterBody;
            } else {
                self.open.pop();
            }
            return Ok(());
        }
        let message = if self.open.iter().any(|open| open.tag == name) {
            format!("`</{name}>`, but {}", self.missing_end_tag())
        } else {
            format!("`</{name}>` closes no open element")
        };
        self.error(offset, message)
    }

    /// Says that the innermost open element is missing its end tag.
    fn missing_end_tag(&mut self) -> String {
        match self.open.last() {
            Some(Open { tag, offset, .. }) => format!(
                "`<{tag}>` (opened at {}) is missing its `</{tag}>`",
                self.tokenizer.locate(*offset)
            ),
            None => "an element is missing its end tag".to_owned(),
        }
    }
}

/// Text.
impl TreeBuilder<'_> {
    fn text(&mut self, range: Range<usize>) -> Result<(), HtmlError> {
        let text = self.tokenizer.decode(range.clone(), References::Decode)?;
        if let Some(message) = self.only_white_space_here()
            && !text.chars().all(is_html_whitespace)
        {
            let raw = &self.tokenizer.source()[range.clone()];
            let first = raw.find(|char| !is_html_whitespace(char)).unwrap_or(0);
            return self.error(range.start + first, message);
        }
        match self.mode {
            Mode::InBody => self.body_text(&text, range)?,
            Mode::InHead | Mode::AfterHead => {
                self.insert_text(self.parent(), &text, range.start)?;
            }
            Mode::AfterBody | Mode::AfterHtml => self.trailing.push_str(&text),
            // Browsers drop white space before `<head>`.
            Mode::Initial | Mode::BeforeHtml | Mode::BeforeHead => {}
        }
        Ok(())
    }

    /// Where only white space is allowed now, the message that refuses other
    /// text.
    fn only_white_space_here(&self) -> Option<&'static str> {
        Some(match self.mode {
            Mode::Initial => "missing `<!DOCTYPE html>` before text",
            Mode::BeforeHtml => "missing `<html>` before text",
            Mode::BeforeHead | Mode::AfterHead => {
                "text directly in `<html>`: a browser would start the body"
            }
            Mode::InHead => "text directly in `<head>`: a browser would start the body",
            Mode::InBody if self.open.last().is_some_and(|open| open.tag == "select") => {
                "text directly in `<select>`: it holds only `<option>` elements and white space"
            }
            Mode::InBody => return None,
            Mode::AfterBody => "content after `</body>`",
            Mode::AfterHtml => "content after `</html>`",
        })
    }

    /// Puts the white space after `</body>` into the body, as a browser
    /// does.
    fn insert_trailing(&mut self) -> Result<(), HtmlError> {
        let trailing = std::mem::take(&mut self.trailing);
        let end = self.tokenizer.source().len();
        if let Some(tail) = self.body_tail {
            let text = self.parsed.dom.text(tail).unwrap_or_default();
            let joined = format!("{text}{trailing}");
            self.parsed
                .dom
                .set_text(tail, &joined)
                .or_else(|error| self.dom_error(error, end))?;
        } else if let Some(body) = self.body {
            self.insert_text(body, &trailing, end)?;
        }
        Ok(())
    }
}
