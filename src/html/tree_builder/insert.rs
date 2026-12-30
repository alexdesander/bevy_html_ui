//! Puts elements and text into the tree, and records the stylesheets and the
//! places in the source that [`Parsed`](super::Parsed) lists.
//!
//! Places are recorded in source order, because the tokenizer finds them
//! cheaply only while they do not go back.

use std::ops::Range;

use super::{Mode, TreeBuilder};
use crate::{
    Location, NodeId,
    dom::{is_html_whitespace, words},
    html::{
        HtmlError, StyleSource,
        tokenizer::{Attribute, References, Tag},
    },
};

impl TreeBuilder<'_> {
    /// The element that the next node goes into.
    pub(super) fn parent(&self) -> NodeId {
        self.open
            .last()
            .map_or(self.parsed.dom.root(), |open| open.node)
    }

    /// Creates the element of a start tag as the last child of the innermost
    /// open element.
    pub(super) fn insert_element(&mut self, tag: &Tag) -> Result<NodeId, HtmlError> {
        let parent = self.parent();
        let dom = &mut self.parsed.dom;
        let created = dom.create_element(&tag.name).and_then(|node| {
            // The attributes come before the insertion, as in a browser, so
            // that a control enters the document with the state they give it.
            for attribute in &tag.attributes {
                dom.set_attribute(node, &attribute.name, &attribute.value)?;
            }
            dom.append_child(parent, node)?;
            Ok(node)
        });
        let node = created.or_else(|error| self.dom_error(error, tag.offset))?;
        if tag.name == "link" {
            self.record_link(node, tag.offset);
        }
        let has_bindings = self.mode == Mode::InBody || tag.name == "body";
        for attribute in &tag.attributes {
            match attribute.name.as_str() {
                "style" => {
                    let location = self.tokenizer.locate(attribute.value_offset);
                    self.parsed.style_attributes.push((node, location));
                }
                "src" if tag.name == "img" => {
                    let location = self.tokenizer.locate(attribute.value_offset);
                    self.parsed.image_sources.push((node, location));
                }
                _ => {}
            }
            if has_bindings {
                self.record_attribute_bindings(node, attribute);
            }
        }
        Ok(node)
    }

    fn record_attribute_bindings(&mut self, node: NodeId, attribute: &Attribute) {
        if attribute.bindings.is_empty() {
            return;
        }
        let locations = attribute
            .bindings
            .iter()
            .map(|&offset| self.tokenizer.locate(offset))
            .collect();
        let name = Some(attribute.name.clone());
        self.parsed.binding_locations.push((node, name, locations));
    }

    /// Records the stylesheet that a `<link>` names, if it names one.
    fn record_link(&mut self, link: NodeId, offset: usize) {
        let dom = &self.parsed.dom;
        let has_rel = |token: &str| {
            dom.attribute(link, "rel")
                .is_some_and(|rel| words(rel).any(|own| own.eq_ignore_ascii_case(token)))
        };
        let is_css = dom.attribute(link, "type").is_none_or(|mime_type| {
            let essence = mime_type.split(';').next().unwrap_or_default();
            let essence = essence.trim_matches(is_html_whitespace);
            essence.is_empty() || essence.eq_ignore_ascii_case("text/css")
        });
        if !has_rel("stylesheet") || has_rel("alternate") || !is_css {
            return;
        }
        let href = dom.attribute(link, "href").unwrap_or_default();
        let href = href.trim_matches(is_html_whitespace);
        if href.is_empty() {
            self.warn(
                offset,
                "`<link rel=\"stylesheet\">` without an `href` was ignored",
            );
            return;
        }
        self.parsed.styles.push(StyleSource::Link {
            href: href.to_owned(),
            media: dom.attribute(link, "media").map(str::to_owned),
            location: self.tokenizer.locate(offset),
        });
    }

    /// Inserts a `<style>` with its text, and records it as a stylesheet if
    /// its `type` is that of CSS.
    pub(super) fn style(&mut self, tag: &Tag) -> Result<(), HtmlError> {
        let node = self.insert_element(tag)?;
        let range = self.tokenizer.raw_text("style", tag.offset)?;
        let css = self.tokenizer.decode(range.clone(), References::Keep)?;
        self.insert_text(node, &css, range.start)?;
        let dom = &self.parsed.dom;
        let is_css = dom
            .attribute(node, "type")
            .is_none_or(|kind| kind.is_empty() || kind.eq_ignore_ascii_case("text/css"));
        if is_css {
            self.parsed.styles.push(StyleSource::Inline {
                css,
                media: dom.attribute(node, "media").map(str::to_owned),
                location: self.tokenizer.locate(range.start),
            });
        }
        Ok(())
    }

    /// Inserts text of the body, and records where its bindings are.
    pub(super) fn body_text(&mut self, text: &str, range: Range<usize>) -> Result<(), HtmlError> {
        let parent = self.parent();
        let node = self.insert_text(parent, text, range.start)?;
        self.body_tail = node.filter(|_| Some(parent) == self.body);
        let Some(node) = node else {
            return Ok(());
        };
        let raw = &self.tokenizer.source()[range.clone()];
        let locations: Vec<Location> = crate::bind::openings(raw)
            .map(|opening| self.tokenizer.locate(range.start + opening))
            .collect();
        if !locations.is_empty() {
            self.parsed.binding_locations.push((node, None, locations));
        }
        Ok(())
    }

    /// Appends a text node to `parent`, unless `text` is empty. `offset` is
    /// where the text starts, for an error.
    pub(super) fn insert_text(
        &mut self,
        parent: NodeId,
        text: &str,
        offset: usize,
    ) -> Result<Option<NodeId>, HtmlError> {
        if text.is_empty() {
            return Ok(None);
        }
        let dom = &mut self.parsed.dom;
        dom.create_text(text)
            .and_then(|node| dom.append_child(parent, node).map(|()| Some(node)))
            .or_else(|error| self.dom_error(error, offset))
    }
}
