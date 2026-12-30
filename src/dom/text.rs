//! The text of text nodes, and the text below an element.

use super::{Dirt, Dom, DomError, NodeId, node::Data};
use crate::limits::MAX_DEPTH;

impl Dom {
    /// The text of a text node.
    pub fn text(&self, node: NodeId) -> Option<&str> {
        match &self.node(node)?.data {
            Data::Text(text) => Some(text),
            _ => None,
        }
    }

    /// Replaces the text of a text node.
    ///
    /// # Errors
    /// [`DomError::NoSuchNode`] or [`DomError::NotText`].
    pub fn set_text(&mut self, node: NodeId, text: &str) -> Result<(), DomError> {
        let Data::Text(own) = &mut self.node_mut(node).ok_or(DomError::NoSuchNode)?.data else {
            return Err(DomError::NotText);
        };
        if own != text {
            text.clone_into(own);
            self.mark(node.index, Dirt::TEXT);
            if let Some(parent) = self.parent(node) {
                self.content_changed(parent);
            }
        }
        Ok(())
    }

    /// The text of a text node, or that of all text nodes below another
    /// node, concatenated in tree order.
    pub fn text_content(&self, node: NodeId) -> String {
        if let Some(text) = self.text(node) {
            return text.to_owned();
        }
        self.descendants(node)
            .filter_map(|node| self.text(node))
            .collect()
    }

    /// Replaces the text of a text node, or the children of an element by one
    /// text node that holds `text`. An empty `text` leaves the element
    /// without children.
    ///
    /// An element whose only child already is a text node with that text
    /// stays as it is, so setting the same text every frame costs no update.
    ///
    /// # Errors
    /// The tree is unchanged on error.
    ///
    /// - [`DomError::NoSuchNode`] if `node` does not exist.
    /// - [`DomError::NotAnElement`] if it is the document node.
    /// - [`DomError::TooDeep`] if an element without children would get a
    ///   text node and sits at [`MAX_DEPTH`].
    /// - [`DomError::TooManyNodes`] if such an element would get one in a
    ///   full document.
    pub fn set_text_content(&mut self, node: NodeId, text: &str) -> Result<(), DomError> {
        if self.text(node).is_some() {
            return self.set_text(node, text);
        }
        self.element_mut(node)?;
        if let Some(child) = self.first_child(node)
            && self.next_sibling(child).is_none()
            && self.text(child) == Some(text)
        {
            return Ok(());
        }
        // Removing a child makes room for the text node, both in number and
        // in depth. So only an element without children can lack the room,
        // and nothing was removed yet when that is found out.
        if !text.is_empty() && self.first_child(node).is_none() && self.depth(node) + 1 > MAX_DEPTH
        {
            return Err(DomError::TooDeep);
        }
        while let Some(child) = self.first_child(node) {
            self.remove(child);
        }
        if !text.is_empty() {
            let child = self.create_text(text)?;
            self.append_child(node, child)?;
        }
        Ok(())
    }
}
