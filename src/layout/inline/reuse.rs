//! Reuse: brings an inline root up to date after a change without shaping
//! its text or laying out what is around it, where that is possible.
//!
//! From the least work to the most:
//!
//! - [`rewalk`](InlineLayout::rewalk): only the paint changed. The lines stay.
//! - [`relist`](InlineLayout::relist): the glyphs stay, the lines are broken
//!   again.
//! - [`adopt`](InlineLayout::adopt) and [`reuse_text`](InlineLayout::reuse_text)
//!   take glyphs that were shaped before from the same key.
//! - [`remeasure`](InlineLayout::remeasure): the text was shaped again, but
//!   its measures may be what they were, so that layout around it stays.

use super::{
    Constraint, ContentSource, InlineLayout, KnownKey, Measure,
    lines::{LineItem, LineRun},
    placed::PlacedIn,
    spans::InlineItem,
    text_builder::TextBuilder,
};
use crate::{
    layout::{BoxTree, LayoutWork, style::style_of},
    style::Styles,
};

/// How many short texts the box tree keeps, and how many of them share a
/// bucket. The digest of a text's key chooses the bucket.
const KEPT_TEXTS: usize = 512;
const BUCKET: usize = 8;

/// What layout last read of a root whose content is one text on one line.
/// [`InlineLayout::remeasure`] compares a changed text against it.
pub(in crate::layout) struct SingleLine {
    measure: Measure,
    /// The min-content and max-content widths, if layout asked for them.
    intrinsic: [Option<f32>; 2],
    run: LineItem,
}

impl InlineLayout {
    /// Lists the content again after its paint changed. The lines stay broken
    /// as they are.
    ///
    /// An element that gained or lost its background may gain or lose boxes
    /// on the lines, so the lines are then placed again.
    pub(in crate::layout) fn rewalk(&mut self, source: ContentSource<'_>) {
        let culled: Vec<bool> = self.spans.iter().map(|span| span.is_culled()).collect();
        self.shaped.prepared = None;
        self.walk(source, TextBuilder::none());
        if self.spans.iter().map(|span| span.is_culled()).eq(culled) {
            return;
        }
        self.restore();
        if let Some((constraint, _)) = self.placed.broken {
            let container = PlacedIn {
                constraint,
                height: self.placed.height,
                offset: self.placed.offset,
            };
            let placement = self.place(source.styles, container);
            self.placed.by_node = self.by_node(&placement.fragments);
            self.placed.fragments = placement.fragments;
        }
    }

    /// Lists the content again, and has the lines broken again before they
    /// are read.
    pub(in crate::layout) fn relist(&mut self, source: ContentSource<'_>) {
        self.forget_measures();
        self.walk(source, TextBuilder::none());
        self.broken = None;
    }

    /// Takes the glyphs of `old`, which was shaped from the key of this root,
    /// for the nodes and boxes of this root.
    pub(in crate::layout) fn adopt(&mut self, mut old: InlineLayout, source: ContentSource<'_>) {
        self.broken = None;
        self.shaped.layout = std::mem::take(&mut old.shaped.layout);
        self.shaped.text = std::mem::take(&mut old.shaped.text);
        self.shaped.key = old.shaped.key;
        self.shaped.hash = old.shaped.hash;
        self.shaped.prepared = None;
        self.box_index = old.box_index;
        self.space = old.space;
        self.forget_measures();
        self.walk(source, TextBuilder::none());
        self.sizes = old.sizes;
        self.sizes.resize(self.edges.len(), Default::default());
    }

    /// Exchanges the shaped text with the one that the box tree keeps for
    /// `key`. Returns whether it keeps one.
    ///
    /// The root's own text goes into the tree either way. Whole texts move,
    /// so a hit copies no glyphs. This works only for a root of one short
    /// text: labels and counters often come back to the same values.
    pub(in crate::layout) fn reuse_text(
        &mut self,
        boxes: &mut BoxTree,
        key: &mut KnownKey,
    ) -> bool {
        let Some(old) = &self.shaped.key else {
            return false;
        };
        if !matches!(self.items.as_slice(), [InlineItem::Text(_)])
            || !self.edges.is_empty()
            || !old.short()
            || !key.key().short()
        {
            return false;
        }
        let hash = key.digest();
        let bucket = |hash: u64| {
            let start = hash as usize % (KEPT_TEXTS / BUCKET) * BUCKET;
            start..start + BUCKET
        };
        boxes.recent.resize_with(KEPT_TEXTS, || None);
        // Take the wanted text, and close its gap: a bucket goes from the
        // newest text to the oldest.
        let wanted = &mut boxes.recent[bucket(hash)];
        let hit = wanted.iter().position(|slot| {
            slot.as_ref()
                .is_some_and(|entry| entry.hash == hash && entry.key.as_ref() == Some(key.key()))
        });
        if let Some(index) = hit {
            wanted[index..].rotate_left(1);
        }
        let found = hit.and_then(|_| wanted[BUCKET - 1].take());
        // The old text replaces the oldest in its bucket, so that a stream of
        // new values does not push out the labels in the other buckets.
        let kept = &mut boxes.recent[bucket(self.shaped.hash)];
        kept.rotate_right(1);
        let mut entry = found.or_else(|| kept[0].take()).unwrap_or_default();
        self.shaped.prepared = self
            .placed
            .broken
            .and_then(|(at, align)| (self.broken == Some(at)).then_some((at.basis()?, align)));
        std::mem::swap(&mut self.shaped, &mut entry);
        kept[0] = Some(entry);
        self.shaped.hash = hash;
        // After a miss the root still counts as shaped until `shape` gives it
        // the new key.
        self.shaped.key.get_or_insert_default();
        hit.is_some()
    }

    /// What layout read of this root, if its content is one text on one line
    /// that was measured only at the width it is placed at.
    ///
    /// Flex and shrink-to-fit layout read no more of such a root than this.
    pub(in crate::layout) fn single_measure(&self) -> Option<SingleLine> {
        let [run @ LineItem::Run(LineRun { span: 1, .. })] = self.shaped.line_items.as_slice()
        else {
            return None;
        };
        let (constraint, _) = self.placed.broken?;
        let measure = self.measures.only_at(constraint)?;
        (matches!(self.items.as_slice(), [InlineItem::Text(_)])
            && self.shaped.frames.len() == 1
            && self.edges.is_empty())
        .then_some(SingleLine {
            measure,
            intrinsic: self.measures.intrinsic,
            run: *run,
        })
    }

    /// Breaks the lines of the changed text as they were placed. Returns
    /// whether every answer that `old` gave layout still holds, so that the
    /// caches of the boxes around it can stay.
    pub(in crate::layout) fn remeasure(
        &mut self,
        styles: &Styles,
        old: SingleLine,
        work: &mut LayoutWork,
    ) -> bool {
        let Some((constraint @ Constraint::Width(width), align)) = self.placed.broken else {
            return false;
        };
        if !self.edges.is_empty() || align != style_of(styles, self.style_node).text_align {
            return false;
        }
        for (at, previous) in [Constraint::MinContent, Constraint::MaxContent]
            .into_iter()
            .zip(old.intrinsic)
        {
            if let Some(previous) = previous
                && self.intrinsic(at) != previous
            {
                return false;
            }
        }
        work.broken += u64::from(self.break_lines(constraint, width, align));
        if self.measure_lines() != old.measure
            || self.shaped.frames != self.placed.frames
            || self.shaped.line_items != [old.run]
        {
            return false;
        }
        self.keep(constraint, old.measure);
        true
    }
}
