//! Notes which entries of the arrays an upload has to write.

use std::ops::Range;

use super::Encoded;

/// For each array of an [`Encoded`], the entries that differ from what was
/// last uploaded. They add up over all patches until an upload clears them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EncodedChanges {
    pub(crate) quads: Ranges,
    pub(crate) glyphs: Ranges,
    pub(crate) clips: Ranges,
    pub(crate) transforms: Ranges,
    pub(crate) blocks: Ranges,
    pub(crate) data: Ranges,
}

impl Encoded {
    pub(crate) fn changes(&self) -> &EncodedChanges {
        &self.changes
    }

    /// Notes that everything has to be uploaded.
    pub(crate) fn mark_all(&mut self) {
        self.changes.quads.add(0..self.quads.len());
        self.changes.glyphs.add(0..self.glyphs.len());
        self.changes.clips.add(0..self.clips.len());
        self.changes.transforms.add(0..self.transforms.len());
        self.changes.blocks.add(0..self.blocks.len());
        self.changes.data.add(0..self.data.len());
    }

    /// Notes that everything was uploaded.
    pub(crate) fn clear_changes(&mut self) {
        let EncodedChanges {
            quads,
            glyphs,
            clips,
            transforms,
            blocks,
            data,
        } = &mut self.changes;
        for ranges in [quads, glyphs, clips, transforms, blocks, data] {
            // Keeps the allocation for the next frame.
            ranges.0.clear();
        }
    }
}

/// Ranges of indices, in order. They neither overlap nor touch.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ranges(pub(crate) Vec<Range<usize>>);

impl Ranges {
    /// Adds a range, and merges it with those it overlaps or touches.
    pub(super) fn add(&mut self, mut range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        let first = self.0.partition_point(|other| other.end < range.start);
        let end = self.0.partition_point(|other| other.start <= range.end);
        if first < end {
            range.start = range.start.min(self.0[first].start);
            range.end = range.end.max(self.0[end - 1].end);
        }
        self.0.splice(first..end, [range]);
    }

    pub(super) fn add_index(&mut self, index: usize) {
        self.add(index..index + 1);
    }

    /// Leaves out all indices from `len` on.
    pub(super) fn truncate(&mut self, len: usize) {
        self.0
            .truncate(self.0.partition_point(|range| range.start < len));
        if let Some(last) = self.0.last_mut() {
            last.end = last.end.min(len);
        }
    }

    /// Adds the indices at which `new` differs from `old`. Both are parts of
    /// the array that start at the index `base`.
    pub(super) fn compare<T: PartialEq>(&mut self, base: usize, old: &[T], new: &[T]) {
        let mut start = None;
        for (index, value) in new.iter().enumerate() {
            if old.get(index) != Some(value) {
                start.get_or_insert(index);
            } else if let Some(start) = start.take() {
                self.add(base + start..base + index);
            }
        }
        if let Some(start) = start {
            self.add(base + start..base + new.len());
        }
    }

    /// Moves all of `added` into the place of `range` in the array `values`,
    /// and adds the indices that this changes.
    pub(super) fn splice<T: PartialEq>(
        &mut self,
        values: &mut Vec<T>,
        range: Range<usize>,
        added: &mut Vec<T>,
    ) {
        self.compare(range.start, &values[range.clone()], added);
        let moves_rest = range.len() != added.len();
        let rest = range.start + added.len();
        values.splice(range, added.drain(..));
        if moves_rest {
            // The ranges after `rest` name entries by their old places. They
            // are all written again anyway.
            self.truncate(rest);
            self.add(rest..values.len());
        }
    }
}
