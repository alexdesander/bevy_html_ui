//! What the owner of a document tells the input method of the system.

use crate::{Document, NodeId, Rect};

/// The focused text field, as the input method of the system needs to know it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImeField {
    /// The field.
    pub node: NodeId,
    /// This number changes when focus moves or the document interrupts a
    /// composition. Input that the input method sent before that must be
    /// dropped.
    pub generation: u64,
    /// Whether to turn the input method on. It stays off for a password.
    pub ime: bool,
    /// The caret in CSS px of the viewport, as it is shown.
    pub caret: Rect,
    /// The virtual keyboard to show.
    pub mode: InputMode,
    /// Whether the field takes line breaks.
    pub multiline: bool,
    /// Whether a composition is open.
    pub composing: bool,
}

/// The virtual keyboard that the `inputmode` attribute of a field asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    /// For any text.
    #[default]
    Text,
    /// No virtual keyboard.
    None,
    /// For a number with a decimal separator.
    Decimal,
    /// For digits.
    Numeric,
    /// For a telephone number.
    Tel,
    /// For a search.
    Search,
    /// For an email address.
    Email,
    /// For a URL.
    Url,
}

impl Document {
    /// The text field that takes input from the input method, with its geometry
    /// as of the last update. A `readonly` field takes none.
    pub fn ime_field(&self) -> Option<ImeField> {
        let node = self.caret_field().filter(|&node| !self.readonly(node))?;
        Some(ImeField {
            node,
            generation: self.dom().ime_generation,
            ime: !self.password(node),
            caret: self.ime_caret(node).unwrap_or_default(),
            mode: self.input_mode(node),
            multiline: self.multiline(node),
            composing: self.composing(node),
        })
    }

    /// The virtual keyboard that `node` asks for.
    pub(crate) fn input_mode(&self, node: NodeId) -> InputMode {
        match self
            .dom()
            .attribute(node, "inputmode")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "none" => InputMode::None,
            "decimal" => InputMode::Decimal,
            "numeric" => InputMode::Numeric,
            "tel" => InputMode::Tel,
            "search" => InputMode::Search,
            "email" => InputMode::Email,
            "url" => InputMode::Url,
            _ => InputMode::Text,
        }
    }
}
