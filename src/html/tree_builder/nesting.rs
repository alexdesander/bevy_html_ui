//! Finds the elements that a browser would not leave where they are written:
//! it would close an element around them first, or move them.
//!
//! Each check returns the message that refuses the element.

use super::TreeBuilder;
use crate::{
    controls::INPUT_TYPES,
    html::{
        tokenizer::Tag,
        vocabulary::{CLOSES_P, STOPS_LI, is_heading},
    },
};

impl TreeBuilder<'_> {
    /// Why the element of `tag` cannot stand where it is in the body.
    pub(super) fn misplaced(&mut self, tag: &Tag) -> Option<String> {
        let name = tag.name.as_str();
        self.in_paragraph(name)
            .or_else(|| self.in_heading(name))
            .or_else(|| self.in_select(name))
            .or_else(|| self.in_option(name))
            .or_else(|| unsupported_input(tag))
            .or_else(|| self.in_its_like(name))
    }

    /// A block inside a `<p>`, unless a `<button>` is between them.
    fn in_paragraph(&mut self, name: &str) -> Option<String> {
        if !CLOSES_P.contains(&name) {
            return None;
        }
        let paragraph = self
            .open
            .iter()
            .rev()
            .take_while(|open| open.tag != "button" && open.tag != "html")
            .find(|open| open.tag == "p")?;
        let at = self.tokenizer.locate(paragraph.offset);
        Some(format!(
            "`<{name}>` inside `<p>` (opened at {at}): a browser would close the paragraph first"
        ))
    }

    /// A heading directly inside another one.
    fn in_heading(&mut self, name: &str) -> Option<String> {
        let parent = self.open.last()?;
        if !is_heading(name) || !is_heading(&parent.tag) {
            return None;
        }
        let at = self.tokenizer.locate(parent.offset);
        Some(format!(
            "`<{name}>` directly inside `<{}>` (opened at {at}): a browser would close the heading first",
            parent.tag
        ))
    }

    /// Something other than an `<option>` directly in a `<select>`, or a
    /// control anywhere inside one.
    fn in_select(&mut self, name: &str) -> Option<String> {
        if self.open.last().is_some_and(|open| open.tag == "select") && name != "option" {
            return Some(format!(
                "`<{name}>` directly in `<select>`: it holds only `<option>` elements and white space"
            ));
        }
        if !matches!(name, "select" | "input" | "textarea") {
            return None;
        }
        let select = self.innermost("select")?;
        let at = self.tokenizer.locate(select);
        Some(format!(
            "`<{name}>` inside `<select>` (opened at {at}): a browser would close the select first"
        ))
    }

    fn in_option(&mut self, name: &str) -> Option<String> {
        if name != "option" {
            return None;
        }
        let option = self.innermost("option")?;
        let at = self.tokenizer.locate(option);
        Some(format!(
            "`<option>` inside `<option>` (opened at {at}): a browser would close the first one"
        ))
    }

    /// An `<a>`, `<button>` or `<li>` inside another one.
    fn in_its_like(&mut self, name: &str) -> Option<String> {
        let outer = match name {
            "li" => self
                .open
                .iter()
                .rev()
                .take_while(|open| open.tag == "li" || !STOPS_LI.contains(&open.tag.as_str()))
                .find(|open| open.tag == "li")
                .map(|open| open.offset),
            "a" | "button" => self.innermost(name),
            _ => None,
        }?;
        let at = self.tokenizer.locate(outer);
        Some(format!(
            "`<{name}>` inside `<{name}>` (opened at {at}): a browser would close the first one"
        ))
    }

    /// Where the innermost open element `tag` was opened.
    fn innermost(&self, tag: &str) -> Option<usize> {
        let open = self.open.iter().rev().find(|open| open.tag == tag);
        open.map(|open| open.offset)
    }
}

/// An `<input>` of a type that this UI does not support.
fn unsupported_input(tag: &Tag) -> Option<String> {
    if tag.name != "input" {
        return None;
    }
    let kind = tag
        .attributes
        .iter()
        .find(|attribute| attribute.name == "type")
        .map_or("", |attribute| attribute.value.as_str());
    let supported = kind.is_empty() || INPUT_TYPES.iter().any(|own| kind.eq_ignore_ascii_case(own));
    (!supported).then(|| {
        format!(
            "`<input type=\"{kind}\">` is not supported: the types are text, password, checkbox, radio and range"
        )
    })
}
