//! Where the output of each item starts in the arrays of an [`Encoded`], so
//! that a patch can replace the output of single items.

use super::Encoded;

/// Where the output of all items is.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Spans {
    /// One for each item, and one more for the end of the last item.
    pub(super) items: Vec<ItemStart>,
    /// Whether the text was encoded with hinting.
    pub(super) hinting: bool,
}

/// Where the output of an item starts in each array. It ends where that of the
/// next item starts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct ItemStart {
    pub(super) quads: u32,
    pub(super) data: u32,
    pub(super) glyphs: u32,
    pub(super) blocks: u32,
    /// How much of the item shows, from 0 to 1, because of the groups around
    /// it that are no pictures.
    pub(super) fade: f32,
}

impl ItemStart {
    /// The start of an item that is encoded next.
    #[inline]
    pub(super) fn at(encoded: &Encoded, fade: f32) -> Self {
        Self {
            quads: encoded.quads.len() as u32,
            data: encoded.data.len() as u32,
            glyphs: encoded.glyphs.len() as u32,
            blocks: encoded.blocks.len() as u32,
            fade,
        }
    }

    /// The start after the output moved by `shift`.
    #[inline]
    pub(super) fn shifted(self, shift: &Shift) -> Self {
        let moved = |at: u32, by: i64| (i64::from(at) + by) as u32;
        Self {
            quads: moved(self.quads, shift.quads),
            data: moved(self.data, shift.data),
            glyphs: moved(self.glyphs, shift.glyphs),
            blocks: moved(self.blocks, shift.blocks),
            fade: self.fade,
        }
    }
}

/// How many entries the output of an item moves on in each array.
#[derive(Default)]
pub(super) struct Shift {
    pub(super) quads: i64,
    pub(super) data: i64,
    pub(super) glyphs: i64,
    pub(super) blocks: i64,
}

impl Shift {
    /// The way from the start of the arrays to `start`.
    pub(super) fn to(start: &ItemStart) -> Self {
        Self {
            quads: start.quads.into(),
            data: start.data.into(),
            glyphs: start.glyphs.into(),
            blocks: start.blocks.into(),
        }
    }

    /// Adds how far the output after `end` moves when output of the size
    /// `added` replaces that from `start` to `end`.
    pub(super) fn replace(&mut self, added: &ItemStart, start: &ItemStart, end: &ItemStart) {
        let growth = |added: u32, start: u32, end: u32| i64::from(added) - i64::from(end - start);
        self.quads += growth(added.quads, start.quads, end.quads);
        self.data += growth(added.data, start.data, end.data);
        self.glyphs += growth(added.glyphs, start.glyphs, end.glyphs);
        self.blocks += growth(added.blocks, start.blocks, end.blocks);
    }
}
