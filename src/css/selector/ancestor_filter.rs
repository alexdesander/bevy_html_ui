//! A Bloom filter over the tags, ids and classes of an element's ancestors. It
//! rules out most selectors with a descendant or child combinator without
//! matching them.
//!
//! A selector can only match if all bits of its [`Selector::ancestor_mask`]
//! are set in the union of the [`Dom::element_mask`]s of the ancestors.

use super::{Combinator, Component, Selector};
use crate::{Dom, NodeId};

/// The two bits that stand for a name. `kind` tells tags, ids and classes
/// apart.
///
/// The hash takes one multiplication per eight bytes of the name. SipHash would
/// take several times as long, and this runs for every tag, id and class of
/// every ancestor.
fn bits(kind: u8, name: &str) -> u64 {
    const MULTIPLIER: u64 = 0xf135_7aea_2e62_a9c5;
    let mut hash = u64::from(kind);
    for chunk in name.as_bytes().chunks(8) {
        let mut word = [0; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        hash = (hash.rotate_left(5) ^ u64::from_le_bytes(word)).wrapping_mul(MULTIPLIER);
    }
    let hash = (hash ^ name.len() as u64).wrapping_mul(MULTIPLIER);
    // The product mixes best in its top bits.
    1 << (hash >> 58) | 1 << ((hash >> 52) & 63)
}

impl Dom {
    /// The bits of the tag, the id and the classes of the element `node`.
    pub(crate) fn element_mask(&self, node: NodeId) -> u64 {
        let Some(tag) = self.tag(node) else { return 0 };
        let mut mask = bits(b' ', tag);
        if let Some(id) = self.id(node) {
            mask |= bits(b'#', id);
        }
        for class in self.classes(node) {
            mask |= bits(b'.', class);
        }
        mask
    }
}

impl Selector {
    /// The bits that the ancestors of an element must have for it to match.
    /// They come from the compounds that are reached by going up only, and not
    /// from those of siblings.
    pub(crate) fn ancestor_mask(&self) -> u64 {
        let mut ancestor = false;
        let mut mask = 0;
        for component in &self.components {
            match component {
                Component::Combinator(c) => {
                    ancestor = matches!(c, Combinator::Child | Combinator::Descendant);
                }
                Component::Type(tag) if ancestor => mask |= bits(b' ', tag),
                Component::Id(id) if ancestor => mask |= bits(b'#', id),
                Component::Class(class) if ancestor => mask |= bits(b'.', class),
                _ => {}
            }
        }
        mask
    }
}
