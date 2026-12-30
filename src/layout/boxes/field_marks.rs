//! What paint draws over the text of the focused text field: the caret, the
//! selection, and the text an input method is composing.
//!
//! Positions are byte offsets in the text of the field.

use super::BoxId;
use crate::{NodeId, css::values::Color};

/// The caret.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Caret {
    pub(crate) field: NodeId,
    /// The inline root of the text.
    pub(crate) root: BoxId,
    /// The position that the caret is at.
    pub(crate) index: usize,
    /// Which side of a soft wrap it is on.
    pub(crate) affinity: parley::Affinity,
    /// `caret-color`.
    pub(crate) color: Color,
    /// Whether it is visible at this moment of its blinking.
    pub(crate) on: bool,
}

/// The selection. It is never empty.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Highlight {
    pub(crate) field: NodeId,
    /// The inline root of the text.
    pub(crate) root: BoxId,
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// The color of the selected text.
    pub(crate) color: Color,
    /// The color behind it.
    pub(crate) background: Color,
}

/// The text that an input method is composing. Paint underlines it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Composition {
    pub(crate) field: NodeId,
    /// The inline root of the text.
    pub(crate) root: BoxId,
    /// The start and end of the composed text.
    pub(crate) range: (usize, usize),
    /// The start and end of the clause that is being converted.
    pub(crate) clause: Option<(usize, usize)>,
    /// The color of the underline, which is that of the text.
    pub(crate) color: Color,
}
