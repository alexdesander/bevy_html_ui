//! What a styling pass leaves for layout and paint to redo.

use super::Damage;
use crate::{NodeId, Owner};

/// What a styling pass found changed.
#[derive(Default)]
pub(crate) struct Changes {
    /// The elements and pseudo-elements whose new style changes something,
    /// each with how much.
    pub(crate) damaged: Vec<(Owner, Damage)>,
    /// The nodes whose list of children changed.
    pub(crate) children: Vec<NodeId>,
    /// The text nodes whose text changed.
    pub(crate) texts: Vec<NodeId>,
    /// The text fields whose new style differs only in the text they show.
    /// Only their line is shaped again.
    pub(crate) fields: Vec<NodeId>,
    /// The elements that came into the tree or moved to another parent.
    pub(crate) moved: Vec<NodeId>,
    /// Whether a text decoration changed, or the color of an element with
    /// one. The text below such an element paints the decoration.
    pub(crate) decorations: bool,
    /// Whether a new style may change the order in which boxes paint, or a
    /// clip, a space or a group.
    pub(crate) restacked: bool,
    /// The elements and pseudo-elements whose new style changes only the
    /// values of a transform or an opacity. Their items stay, in the same
    /// spaces and groups, and only the tables beside the items change.
    pub(crate) tables: Vec<Owner>,
    /// Whether a part of a select that the top layer shows came or went.
    pub(crate) top_layer: bool,
}

impl Changes {
    pub(crate) fn is_empty(&self) -> bool {
        !self.decorations && !self.top_layer && self.len() == 0
    }

    /// The number of nodes listed. A node counts once for each list it is in.
    pub(crate) fn len(&self) -> usize {
        self.damaged.len()
            + self.children.len()
            + self.texts.len()
            + self.fields.len()
            + self.moved.len()
            + self.tables.len()
    }
}
