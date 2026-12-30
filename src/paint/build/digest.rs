//! Digests of text.
//!
//! A text item only names its inline root, so equal items do not mean equal
//! text. The digests tell whether the glyphs, places and colors changed.

use crate::{
    layout::{Highlight, InlineLayout},
    paint::bytes,
};

/// A digest of a sequence of words.
#[derive(Default)]
struct Digest(u64);

impl Digest {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

/// The digest of the text of one inline root, of all its layers. `selection`
/// is the selection in it, which changes the color of glyphs.
pub(super) fn root_digest(inline: &InlineLayout, selection: Option<Highlight>) -> u64 {
    let mut digest = Digest::default();
    inline.digest(&mut |word| digest.add(word));
    if let Some(selection) = selection {
        digest.add(selection.start as u64);
        digest.add(selection.end as u64);
        digest.add(u64::from(u32::from_le_bytes(bytes(selection.color))));
    }
    digest.0
}

/// The digest of all text in a display list, from those of its inline roots.
pub(in crate::paint) fn list_digest(roots: &[Option<u64>], scale: f32) -> u64 {
    let mut digest = Digest::default();
    for (index, root) in roots.iter().enumerate() {
        if let Some(root) = root {
            digest.add(index as u64);
            digest.add(*root);
        }
    }
    // Glyphs change with the scale even where no item does.
    digest.add(u64::from(scale.to_bits()));
    digest.0
}
