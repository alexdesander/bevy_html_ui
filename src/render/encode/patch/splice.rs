//! Replaces the output of single items.

use std::ops::Range;

use super::edits::edits;
use crate::{
    paint::{DisplayList, Item, ListChange, Splice},
    render::{
        encode::{
            Encoded, FadedItem, QuadInstance,
            batch::image_of,
            data::GRADIENT_STOPS_WORD,
            item::Encoder,
            starts::{ItemStart, Shift, Spans},
        },
        text::GlyphInstance,
    },
};

/// Encodes the items that `change` names again, and moves the output of the
/// others. `encoder` has to be a new one for the changed document.
///
/// Returns whether that was possible.
pub(super) fn splice_items(
    encoded: &mut Encoded,
    mut encoder: Encoder,
    change: &ListChange,
) -> bool {
    let list = encoder.list;
    let Some(Spans {
        items: old,
        hinting,
    }) = encoded.spans.take()
    else {
        return false;
    };
    if hinting != encoder.hinting {
        return false;
    }
    let count = old.len() - 1;
    let Some(edits) = edits(change, list, count) else {
        return false;
    };
    if edits.iter().any(|edit| touches_group(edit, &old, list)) {
        return false;
    }
    // Text items need the clips.
    encoder.encoded.clips = std::mem::take(&mut encoded.clips);
    let mut splicer = Splicer {
        encoded,
        encoder,
        old,
        new: Vec::with_capacity(list.items.len() + 1),
        shift: Shift::default(),
    };
    let mut next = 0;
    for edit in edits {
        splicer.keep(next..edit.old.start);
        next = edit.old.end;
        splicer.replace(edit);
    }
    splicer.keep(next..count);
    splicer.finish();
    true
}

/// Whether an edit changes a group, or items that a group fades one by one. A
/// new item would have to fade as well, and a group could become a picture.
fn touches_group(edit: &Splice, old: &[ItemStart], list: &DisplayList) -> bool {
    // An edit that only adds items replaces none, and the item after it tells
    // how much shows there.
    let replaced = &old[edit.old.start..edit.old.end.max(edit.old.start + 1)];
    replaced.iter().any(|start| start.fade < 1.0)
        || list.items[edit.new.clone()].iter().any(is_group_edge)
}

fn is_group_edge(item: &Item) -> bool {
    matches!(item, Item::BeginGroup { .. } | Item::EndGroup)
}

/// Goes through the items of the old list in order, and keeps or replaces
/// their output.
struct Splicer<'e, 'd> {
    encoded: &'e mut Encoded,
    /// Encodes the new items. Its output is only a buffer, and moves into
    /// `encoded` after each edit.
    encoder: Encoder<'d>,
    /// Where the output of each item of the old list started.
    old: Vec<ItemStart>,
    /// Where the output of each item of the new list starts, so far.
    new: Vec<ItemStart>,
    /// How far the edits so far moved what comes after them.
    shift: Shift,
}

impl Splicer<'_, '_> {
    /// Keeps the items `range` of the old list. Their output has moved with
    /// the edits before it, but its indices of words and blocks have not.
    fn keep(&mut self, range: Range<usize>) {
        let shift = &self.shift;
        let first = self.old[range.start].shifted(shift);
        let last = self.old[range.end].shifted(shift);
        self.new
            .extend(self.old[range].iter().map(|start| start.shifted(shift)));

        let encoded = &mut *self.encoded;
        let quads = first.quads as usize..last.quads as usize;
        let glyphs = first.glyphs as usize..last.glyphs as usize;
        if shift.data != 0 {
            for index in quads.clone() {
                if encoded.quads[index].flags != 0 {
                    encoded.changes.quads.add_index(index);
                }
            }
            move_words(&mut encoded.quads[quads], &mut encoded.data, 0, shift.data);
        }
        if shift.blocks != 0 {
            encoded.changes.glyphs.add(glyphs.clone());
            move_blocks(&mut encoded.glyphs[glyphs], shift.blocks);
        }
    }

    /// Replaces the items `edit.old` of the old list with the items `edit.new`
    /// of the new one.
    fn replace(&mut self, edit: Splice) {
        let start = self.old[edit.old.start].shifted(&self.shift);
        let end = self.old[edit.old.end].shifted(&self.shift);
        let base = Shift::to(&start);
        let list = self.encoder.list;
        for item in &list.items[edit.new] {
            let start = ItemStart::at(&self.encoder.encoded, 1.0);
            self.new.push(start.shifted(&base));
            self.encoder.item(item);
        }

        let added = &mut self.encoder.encoded;
        let size = ItemStart::at(added, 1.0);
        move_words(&mut added.quads, &mut added.data, base.data, base.data);
        move_blocks(&mut added.glyphs, base.blocks);
        let Encoded {
            changes,
            quads,
            data,
            glyphs,
            blocks,
            ..
        } = &mut *self.encoded;
        let range = |start: u32, end: u32| start as usize..end as usize;
        changes
            .quads
            .splice(quads, range(start.quads, end.quads), &mut added.quads);
        changes
            .data
            .splice(data, range(start.data, end.data), &mut added.data);
        changes
            .glyphs
            .splice(glyphs, range(start.glyphs, end.glyphs), &mut added.glyphs);
        changes
            .blocks
            .splice(blocks, range(start.blocks, end.blocks), &mut added.blocks);
        self.shift.replace(&size, &start, &end);
    }

    /// Brings everything else up to date, after all items were kept or
    /// replaced.
    fn finish(mut self) {
        let end = self.old[self.old.len() - 1].shifted(&self.shift);
        self.new.push(end);
        let encoded = self.encoded;
        encoded.clips = self.encoder.encoded.clips;
        encoded.batches.clear();
        for (item, pair) in self.encoder.list.items.iter().zip(self.new.windows(2)) {
            let [start, end] = [pair[0], pair[1]];
            if start.quads < end.quads {
                let image = image_of(item, self.encoder.images);
                encoded.batch_quads(start.quads..end.quads, image);
            }
            if start.glyphs < end.glyphs {
                encoded.batch_glyphs(start.glyphs..end.glyphs);
            }
        }
        // The edits left out the faded items themselves, but may have moved
        // them.
        if !encoded.faded.is_empty() {
            encoded.faded.clear();
            encoded
                .faded
                .extend(faded_items(self.encoder.list, &self.new));
        }
        encoded.spans = Some(Spans {
            items: self.new,
            hinting: self.encoder.hinting,
        });
    }
}

/// The items of `list` that groups fade one by one. `starts` is where the
/// output of each starts.
fn faded_items(list: &DisplayList, starts: &[ItemStart]) -> impl Iterator<Item = FadedItem> {
    let items = list.items.iter().zip(starts.windows(2)).enumerate();
    items
        .filter(|(_, (item, pair))| pair[0].fade < 1.0 && !is_group_edge(item))
        .map(|(index, (_, pair))| FadedItem {
            item: index as u32,
            quads: pair[0].quads..pair[1].quads,
            glyphs: pair[0].glyphs..pair[1].glyphs,
        })
}

/// Corrects the indices of words in `quads`, after the words themselves moved
/// by `by`. `data` starts with the word of the index `base`.
fn move_words(quads: &mut [QuadInstance], data: &mut [u32], base: i64, by: i64) {
    if by == 0 {
        return;
    }
    let gradient = QuadInstance::LINEAR | QuadInstance::RADIAL;
    for quad in quads {
        // Only quads with flags have words.
        if quad.flags == 0 {
            continue;
        }
        quad.data = moved(quad.data, by);
        // The words of a gradient hold an index of further words.
        if quad.flags & QuadInstance::TILED != 0 && quad.flags & gradient != 0 {
            let words = (i64::from(quad.data) - base) as usize;
            if let Some(stops) = data.get_mut(words + GRADIENT_STOPS_WORD) {
                *stops = moved(*stops, by);
            }
        }
    }
}

/// Corrects the indices of blocks in `glyphs`, after the blocks moved by `by`.
fn move_blocks(glyphs: &mut [GlyphInstance], by: i64) {
    if by == 0 {
        return;
    }
    for glyph in glyphs {
        glyph.block = moved(glyph.block, by);
    }
}

fn moved(index: u32, by: i64) -> u32 {
    (i64::from(index) + by) as u32
}
