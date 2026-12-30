//! The attributes of an element, and its id and classes, which are read from
//! them.

use smol_str::SmolStr;

use super::{
    Dom, DomError, NodeId,
    syntax::{is_html_whitespace, lowercase, valid_attribute_name, words},
};
use crate::limits::MAX_ATTRIBUTES;

/// Attributes.
impl Dom {
    /// The value of an element's attribute. `name` is matched ASCII
    /// case-insensitively.
    pub fn attribute(&self, node: NodeId, name: &str) -> Option<&str> {
        let element = self.element(node)?;
        element
            .attributes
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// An element's attributes as names, in lowercase, and values, in the
    /// order they were first set.
    pub fn attributes(&self, node: NodeId) -> impl Iterator<Item = (&str, &str)> {
        self.element(node)
            .into_iter()
            .flat_map(|element| &element.attributes)
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    /// Sets an attribute of an element. The name is stored in lowercase.
    ///
    /// # Errors
    /// - [`DomError::NoSuchNode`] if `node` does not exist.
    /// - [`DomError::NotAnElement`] if it is not an element.
    /// - [`DomError::InvalidAttribute`] if `name` is not a valid attribute
    ///   name.
    /// - [`DomError::TooManyAttributes`] if the attribute is new and the
    ///   element already has [`MAX_ATTRIBUTES`].
    pub fn set_attribute(&mut self, node: NodeId, name: &str, value: &str) -> Result<(), DomError> {
        let element = self.element_mut(node)?;
        if !valid_attribute_name(name) {
            return Err(DomError::InvalidAttribute);
        }
        let name = lowercase(name);
        let full = element.attributes.len() >= MAX_ATTRIBUTES;
        let found = element.attributes.iter().find(|(key, _)| *key == name);
        match found {
            Some((_, old)) if old == value => return Ok(()),
            None if full => return Err(DomError::TooManyAttributes),
            _ => {}
        }
        self.control_attribute_changing(node, &name);
        let element = self.element_mut(node)?;
        match element.attributes.iter_mut().find(|(key, _)| *key == name) {
            Some((_, old)) => value.clone_into(old),
            None => {
                if name == "id" {
                    const { assert!(MAX_ATTRIBUTES <= 256) };
                    element.id_index = Some(element.attributes.len() as u8);
                }
                element.attributes.push((name.clone(), value.to_owned()));
            }
        }
        if name == "class" {
            element.classes = parse_classes(value);
        }
        self.control_attribute_changed(node, &name);
        self.mark_attribute(node, name);
        Ok(())
    }

    /// Removes an attribute of an element, if it has it.
    ///
    /// # Errors
    /// [`DomError::NoSuchNode`] or [`DomError::NotAnElement`].
    pub fn remove_attribute(&mut self, node: NodeId, name: &str) -> Result<(), DomError> {
        let element = self.element_mut(node)?;
        let Some(position) = element
            .attributes
            .iter()
            .position(|(key, _)| key.eq_ignore_ascii_case(name))
        else {
            return Ok(());
        };
        let name = element.attributes[position].0.clone();
        self.control_attribute_changing(node, &name);
        let element = self.element_mut(node)?;
        element.attributes.remove(position);
        if let Some(index) = element.id_index {
            if position == index as usize {
                element.id_index = None;
            } else if position < index as usize {
                element.id_index = Some(index - 1);
            }
        }
        if name == "class" {
            element.classes.clear();
        }
        self.control_attribute_changed(node, &name);
        self.mark_attribute(node, name);
        Ok(())
    }

    /// An element's `id` attribute.
    pub fn id(&self, node: NodeId) -> Option<&str> {
        let element = self.element(node)?;
        Some(&element.attributes[element.id_index? as usize].1)
    }
}

/// Classes. They always are the words of the `class` attribute, so changing
/// them rewrites it.
impl Dom {
    /// An element's classes, in the order of its `class` attribute.
    pub fn classes(&self, node: NodeId) -> &[SmolStr] {
        self.element(node)
            .map_or(&[], |element| element.classes.as_slice())
    }

    /// Whether an element has `class`.
    pub fn has_class(&self, node: NodeId, class: &str) -> bool {
        self.classes(node).iter().any(|own| own == class)
    }

    /// Adds a class to an element, unless it has it already, and rewrites
    /// its `class` attribute.
    ///
    /// # Errors
    /// As [`toggle_class`](Self::toggle_class).
    pub fn add_class(&mut self, node: NodeId, class: &str) -> Result<(), DomError> {
        self.toggle_class(node, class, true)
    }

    /// Removes a class from an element, if it has it, and rewrites its
    /// `class` attribute.
    ///
    /// # Errors
    /// As [`toggle_class`](Self::toggle_class).
    pub fn remove_class(&mut self, node: NodeId, class: &str) -> Result<(), DomError> {
        self.toggle_class(node, class, false)
    }

    /// Adds a class to an element if `on`, else removes it, as
    /// [`add_class`](Self::add_class) and
    /// [`remove_class`](Self::remove_class) do.
    ///
    /// # Errors
    /// - [`DomError::NoSuchNode`] or [`DomError::NotAnElement`].
    /// - [`DomError::InvalidClass`] if `class` is empty or holds white space.
    /// - [`DomError::TooManyAttributes`] if the class is new and the element
    ///   has neither a `class` attribute nor room for one.
    pub fn toggle_class(&mut self, node: NodeId, class: &str, on: bool) -> Result<(), DomError> {
        self.element_mut(node)?;
        if class.is_empty() || class.contains(is_html_whitespace) {
            return Err(DomError::InvalidClass);
        }
        if self.has_class(node, class) == on {
            return Ok(());
        }
        let mut classes = self.classes(node).to_vec();
        if on {
            classes.push(class.into());
        } else {
            classes.retain(|own| own != class);
        }
        self.set_attribute(node, "class", &classes.join(" "))
    }
}

/// The words of a `class` attribute, without repeats.
fn parse_classes(value: &str) -> Vec<SmolStr> {
    let mut classes: Vec<SmolStr> = Vec::new();
    for class in words(value) {
        if !classes.iter().any(|own| own == class) {
            classes.push(class.into());
        }
    }
    classes
}
