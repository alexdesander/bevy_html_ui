//! Why a change to a tree is refused.

use std::{error, fmt};

use crate::limits::{MAX_ATTRIBUTES, MAX_DEPTH, MAX_NODES};

/// Why a change to a [`Dom`](super::Dom) was refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DomError {
    /// An id names no node: the node was removed, or the id belongs to
    /// another `Dom`.
    NoSuchNode,
    /// A tag name is not an ASCII letter followed by ASCII letters, digits,
    /// `-` or `_`.
    InvalidTag,
    /// The document already holds [`MAX_NODES`] nodes.
    TooManyNodes,
    /// The node, or one of its descendants, would sit deeper than
    /// [`MAX_DEPTH`].
    TooDeep,
    /// The parent is a text node, which has no children.
    NotAParent,
    /// The child is the document node, the parent itself or one of the
    /// parent's ancestors.
    Cycle,
    /// The node to insert before is not a child of the parent.
    NotAChild,
    /// The node is not an element, so it has no attributes, classes or
    /// state.
    NotAnElement,
    /// The node is not a text node, so it has no text of its own.
    NotText,
    /// An attribute name is empty, or it holds white space, a control
    /// character or one of `"'<>/=`.
    InvalidAttribute,
    /// The element already has [`MAX_ATTRIBUTES`] attributes.
    TooManyAttributes,
    /// A class name is empty or holds white space.
    InvalidClass,
    /// The document node would get a text child or a second element child.
    /// It holds at most one element and no text.
    DocumentChild,
}

impl fmt::Display for DomError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoSuchNode => write!(formatter, "the node does not exist"),
            Self::InvalidTag => write!(formatter, "the tag name is not valid"),
            Self::TooManyNodes => write!(formatter, "the document has {MAX_NODES} nodes"),
            Self::TooDeep => write!(
                formatter,
                "a node would be nested deeper than {MAX_DEPTH} levels"
            ),
            Self::NotAParent => write!(formatter, "a text node cannot have children"),
            Self::Cycle => write!(
                formatter,
                "the node cannot become a child of itself or of its descendants"
            ),
            Self::NotAChild => write!(formatter, "the reference node is not a child of the parent"),
            Self::NotAnElement => write!(formatter, "the node is not an element"),
            Self::NotText => write!(formatter, "the node is not a text node"),
            Self::InvalidAttribute => write!(formatter, "the attribute name is not valid"),
            Self::TooManyAttributes => {
                write!(formatter, "the element has {MAX_ATTRIBUTES} attributes")
            }
            Self::InvalidClass => write!(formatter, "the class name is not valid"),
            Self::DocumentChild => {
                write!(formatter, "the document node holds one element and no text")
            }
        }
    }
}

impl error::Error for DomError {}
