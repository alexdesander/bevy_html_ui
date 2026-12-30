//! Cuts the source into tags, comments and text, and checks how each is
//! written.

use std::ops::Range;

use smol_str::SmolStr;

use super::{HtmlError, entities::read_reference, vocabulary::is_binding_attribute};
use crate::{
    Location, bind,
    diagnostic::{Locator, bom},
    dom::{is_html_whitespace, lowercase, valid_attribute_name, valid_tag},
    limits::MAX_ATTRIBUTES,
};

/// Reads the source from front to back. Offsets are in bytes.
pub(super) struct Tokenizer<'a> {
    source: &'a str,
    /// Where the next token starts.
    position: usize,
    locator: Locator<'a>,
}

/// A part of the source.
pub(super) enum Token {
    /// `<!DOCTYPE html>`, with where it starts.
    Doctype(usize),
    Comment,
    Start(Tag),
    End {
        name: SmolStr,
        /// Where the tag starts.
        offset: usize,
    },
    /// Everything up to the next `<`. [`Tokenizer::decode`] gives its text.
    Text(Range<usize>),
}

/// A start tag.
pub(super) struct Tag {
    /// In lowercase.
    pub(super) name: SmolStr,
    /// In source order, each name once.
    pub(super) attributes: Vec<Attribute>,
    pub(super) self_closing: bool,
    /// Where the tag starts.
    pub(super) offset: usize,
}

/// An attribute of a start tag.
pub(super) struct Attribute {
    /// In lowercase.
    pub(super) name: SmolStr,
    /// Empty if the attribute has no value.
    pub(super) value: String,
    /// Where the value starts, after its quote.
    pub(super) value_offset: usize,
    /// Where the bindings in the value are: each `{{`, or the start of the
    /// value of a binding attribute.
    pub(super) bindings: Vec<usize>,
}

/// What to do with the character references in a piece of text.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum References {
    Decode,
    /// Leave them as they are, as in `<style>`.
    Keep,
}

impl<'a> Tokenizer<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            position: bom(source),
            locator: Locator::new(source),
        }
    }

    pub(super) fn source(&self) -> &'a str {
        self.source
    }

    /// The line and the column of `offset`. This is cheap as long as the
    /// offsets asked for do not go back.
    pub(super) fn locate(&mut self, offset: usize) -> Location {
        self.locator.at(offset)
    }

    /// Refuses the document for a problem at `offset`.
    pub(super) fn error<T>(
        &mut self,
        offset: usize,
        message: impl Into<String>,
    ) -> Result<T, HtmlError> {
        Err(HtmlError {
            location: self.locate(offset),
            message: message.into(),
        })
    }

    /// Reads the next token. `None` at the end of the source.
    pub(super) fn next_token(&mut self) -> Result<Option<Token>, HtmlError> {
        let rest = self.rest();
        let token = if rest.is_empty() {
            return Ok(None);
        } else if rest.starts_with("<!--") {
            self.comment()?;
            Token::Comment
        } else if rest.starts_with("<!") {
            Token::Doctype(self.doctype()?)
        } else if rest.starts_with("</") {
            self.end_tag()?
        } else if let Some(after) = rest.strip_prefix('<') {
            if !after.starts_with(|char: char| char.is_ascii_alphabetic()) {
                return self.error(
                    self.position,
                    "a `<` that starts no tag: write `&lt;` for the character",
                );
            }
            Token::Start(self.start_tag()?)
        } else {
            let start = self.position;
            self.position += self.until(|char| char == '<').len();
            Token::Text(start..self.position)
        };
        Ok(Some(token))
    }

    fn comment(&mut self) -> Result<(), HtmlError> {
        let offset = self.position;
        let start = offset + "<!--".len();
        let rest = &self.source[start..];
        if rest.starts_with('>') || rest.starts_with("->") {
            return self.error(offset, "`<!-->` and `<!--->` are not valid comments");
        }
        let mut search = 0;
        while let Some(found) = rest[search..].find("--") {
            let dashes = search + found;
            let after = &rest[dashes + 2..];
            if after.starts_with('>') {
                self.position = start + dashes + "-->".len();
                return Ok(());
            }
            if after.starts_with("!>") {
                return self.error(start + dashes, "a comment ends with `--!>`: write `-->`");
            }
            // The second `-` can be the first one of the end: `--->`.
            search = dashes + 1;
        }
        self.error(offset, "the comment has no `-->`")
    }

    /// Reads a doctype and returns where it starts.
    fn doctype(&mut self) -> Result<usize, HtmlError> {
        let offset = self.position;
        let Some(after) = strip_doctype(self.rest()) else {
            return self.error(offset, "only `<!DOCTYPE html>` is supported after `<!`");
        };
        self.position = self.source.len() - after.len();
        Ok(offset)
    }

    fn start_tag(&mut self) -> Result<Tag, HtmlError> {
        let offset = self.position;
        self.position += 1;
        let name = self.tag_name()?;
        let mut attributes: Vec<Attribute> = Vec::new();
        loop {
            let separated = self.skip_whitespace();
            let rest = self.rest();
            let self_closing = rest.starts_with("/>");
            if self_closing || rest.starts_with('>') {
                self.position += if self_closing { 2 } else { 1 };
                return Ok(Tag {
                    name,
                    attributes,
                    self_closing,
                    offset,
                });
            }
            if rest.is_empty() {
                return self.error(offset, format!("the tag `<{name}` has no `>`"));
            }
            if rest.starts_with('/') {
                return self.error(self.position, "a `/` inside a tag");
            }
            if !separated {
                return self.error(self.position, "attributes need whitespace between them");
            }
            let attribute_offset = self.position;
            let attribute = self.attribute()?;
            if attributes.iter().any(|other| other.name == attribute.name) {
                let message = format!("duplicate attribute `{}`", attribute.name);
                return self.error(attribute_offset, message);
            }
            if attributes.len() == MAX_ATTRIBUTES {
                return self.error(
                    attribute_offset,
                    format!("an element has more than {MAX_ATTRIBUTES} attributes"),
                );
            }
            attributes.push(attribute);
        }
    }

    fn attribute(&mut self) -> Result<Attribute, HtmlError> {
        let raw = self.until(|char| is_html_whitespace(char) || matches!(char, '/' | '>' | '='));
        if !valid_attribute_name(raw) {
            return self.error(
                self.position,
                format!("`{raw}` is not a valid attribute name"),
            );
        }
        let name = lowercase(raw);
        self.position += raw.len();
        let value = self.attribute_value()?;
        let bindings = if is_binding_attribute(&name) {
            vec![value.start]
        } else {
            // References are not decoded yet, so `&#123;{` opens nothing.
            bind::openings(&self.source[value.clone()])
                .map(|opening| value.start + opening)
                .collect()
        };
        Ok(Attribute {
            name,
            value_offset: value.start,
            value: self.decode(value, References::Decode)?,
            bindings,
        })
    }

    /// Reads the `=` and the value after an attribute's name, and returns
    /// where the value is, without its quotes. An attribute without a value
    /// has an empty one right after its name.
    fn attribute_value(&mut self) -> Result<Range<usize>, HtmlError> {
        let after_name = self.position;
        self.skip_whitespace();
        if self.peek() != Some(b'=') {
            self.position = after_name;
            return Ok(after_name..after_name);
        }
        self.position += 1;
        self.skip_whitespace();
        let offset = self.position;
        match self.peek() {
            Some(quote @ (b'"' | b'\'')) => {
                let start = offset + 1;
                let Some(length) = self.source[start..].find(char::from(quote)) else {
                    return self.error(offset, "the attribute value has no closing quote");
                };
                self.position = start + length + 1;
                Ok(start..start + length)
            }
            None | Some(b'>') => self.error(offset, "an attribute value is missing after `=`"),
            Some(_) => {
                let raw = self.until(|char| is_html_whitespace(char) || char == '>');
                if let Some(bad) = raw.find(['"', '\'', '<', '=', '`']) {
                    return self.error(
                        offset + bad,
                        "an unquoted attribute value holds `\"`, `'`, `<`, `=` or `` ` ``: quote it",
                    );
                }
                self.position += raw.len();
                Ok(offset..self.position)
            }
        }
    }

    fn end_tag(&mut self) -> Result<Token, HtmlError> {
        let offset = self.position;
        self.position += "</".len();
        if !self.peek().is_some_and(|byte| byte.is_ascii_alphabetic()) {
            return self.error(
                offset,
                "`</` that starts no end tag: write `&lt;/` for the text",
            );
        }
        let name = self.tag_name()?;
        self.skip_whitespace();
        if self.peek() != Some(b'>') {
            return self.error(
                offset,
                format!("the end tag `</{name}` must close with `>`, without attributes or `/`"),
            );
        }
        self.position += 1;
        Ok(Token::End { name, offset })
    }

    /// Reads a tag name, which ends where a browser ends it.
    fn tag_name(&mut self) -> Result<SmolStr, HtmlError> {
        let name = self.until(|char| is_html_whitespace(char) || matches!(char, '/' | '>'));
        if !valid_tag(name) {
            return self.error(
                self.position,
                format!("`{name}` is not a valid tag name: use ASCII letters, digits, `-` and `_`"),
            );
        }
        self.position += name.len();
        Ok(lowercase(name))
    }

    /// Reads the content and the end tag of an element whose content is all
    /// text: `style`, `script`, `title` or `textarea`. Returns where the text
    /// is. `tag_offset` is where the start tag of the element is.
    pub(super) fn raw_text(
        &mut self,
        name: &str,
        tag_offset: usize,
    ) -> Result<Range<usize>, HtmlError> {
        let start = self.position;
        let mut search = start;
        let end = loop {
            let Some(found) = self.source[search..].find("</") else {
                return self.error(tag_offset, format!("`<{name}>` is missing its `</{name}>`"));
            };
            let at = search + found;
            if self.is_end_tag(at, name) {
                break at;
            }
            search = at + "</".len();
        };
        self.position = end;
        self.end_tag()?;
        Ok(start..end)
    }

    /// Whether the `</` at `offset` starts an end tag for `name`, as a
    /// browser finds the end of raw text.
    fn is_end_tag(&self, offset: usize, name: &str) -> bool {
        let bytes = &self.source.as_bytes()[offset + "</".len()..];
        let named = bytes
            .get(..name.len())
            .is_some_and(|tag| tag.eq_ignore_ascii_case(name.as_bytes()));
        named
            && bytes.get(name.len()).is_some_and(|&byte| {
                matches!(byte, b'/' | b'>') || is_html_whitespace(char::from(byte))
            })
    }

    /// The text of `range`, with every line break as a line feed.
    pub(super) fn decode(
        &mut self,
        range: Range<usize>,
        references: References,
    ) -> Result<String, HtmlError> {
        let raw = &self.source[range.clone()];
        let mut text = String::with_capacity(raw.len());
        let mut chars = raw.char_indices().peekable();
        while let Some((index, char)) = chars.next() {
            match char {
                '\r' => {
                    text.push('\n');
                    chars.next_if(|&(_, next)| next == '\n');
                }
                '\0' => return self.error(range.start + index, "a NUL character"),
                '&' if references == References::Decode => {
                    let reference = match read_reference(&raw[index..]) {
                        Ok(reference) => reference,
                        Err(message) => return self.error(range.start + index, message),
                    };
                    text.push(reference.char);
                    // References are ASCII, one byte per character.
                    for _ in 1..reference.length {
                        chars.next();
                    }
                }
                _ => text.push(char),
            }
        }
        Ok(text)
    }

    fn rest(&self) -> &'a str {
        &self.source[self.position..]
    }

    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.position).copied()
    }

    /// The source up to the next character that `stop` accepts, or to its
    /// end.
    fn until(&self, stop: impl FnMut(char) -> bool) -> &'a str {
        let rest = self.rest();
        &rest[..rest.find(stop).unwrap_or(rest.len())]
    }

    /// Skips white space and tells whether there was any.
    fn skip_whitespace(&mut self) -> bool {
        let start = self.position;
        while self
            .peek()
            .is_some_and(|byte| is_html_whitespace(char::from(byte)))
        {
            self.position += 1;
        }
        self.position > start
    }
}

/// `text` after the `<!DOCTYPE html>` it starts with, or `None` if it starts
/// with something else.
fn strip_doctype(text: &str) -> Option<&str> {
    let after_keyword = strip_keyword(text, "<!doctype")?;
    let name = after_keyword.trim_start_matches(is_html_whitespace);
    if name.len() == after_keyword.len() {
        return None;
    }
    strip_keyword(name, "html")?
        .trim_start_matches(is_html_whitespace)
        .strip_prefix('>')
}

/// `text` without the `keyword` at its start, in any case.
fn strip_keyword<'a>(text: &'a str, keyword: &str) -> Option<&'a str> {
    let (start, rest) = text.split_at_checked(keyword.len())?;
    start.eq_ignore_ascii_case(keyword).then_some(rest)
}
