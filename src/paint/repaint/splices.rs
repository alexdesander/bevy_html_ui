//! Puts items that were painted again into the display list, and records how it
//! changed.

use std::ops::Range;

use super::{Repainted, steps::RepaintedStep, top_layer::TopLayerPaint};
use crate::paint::{
    DisplayList, InlineKey, Item, ListChange, Splice, build::list_digest, kept::Kept,
};

/// Replaces the items of `list` that differ from what was `repainted`, and
/// updates `kept`. Returns whether the content of the list changed.
pub(super) fn put_in_place(
    list: &mut DisplayList,
    kept: &mut Kept,
    repainted: Repainted,
    scale: f32,
) -> bool {
    let Repainted { steps, top, totals } = repainted;
    let mut change = ListChange::since(list.revision);
    let mut replacements = Replacements::default();
    let old_top_items = kept.top_items..list.items.len() - list.highlight;
    change.texts = replace_steps(list, kept, steps, &totals.digests, &mut replacements);
    if let Some(top) = top {
        change.appended = replace_top_layer(list, kept, top, old_top_items, &mut replacements);
    }
    change.splices = replacements.apply(&mut list.items);

    let text = list_digest(&totals.digests, scale);
    let changed = !change.splices.is_empty() || change.appended.is_some() || text != list.text;
    list.text = text;
    list.change = Some(change);
    kept.digests = totals.digests;
    kept.weight = totals.weight;
    changed
}

/// Items of a list to replace, with the new ones, in order.
#[derive(Default)]
struct Replacements(Vec<(Range<usize>, Vec<Item>)>);

impl Replacements {
    /// Replaces the items `old`, which come after all others that are replaced,
    /// with `new`. Neighbors become one replacement.
    fn add(&mut self, old: Range<usize>, new: Vec<Item>) {
        match self.0.last_mut() {
            Some((last, items)) if last.end == old.start => {
                last.end = old.end;
                items.extend(new);
            }
            _ => self.0.push((old, new)),
        }
    }

    /// Replaces the items in `list`.
    fn apply(self, list: &mut Vec<Item>) -> Vec<Splice> {
        let mut splices = Vec::with_capacity(self.0.len());
        let mut shift = 0;
        for (old, new) in &self.0 {
            splices.push(Splice {
                old: old.clone(),
                new: shifted(old.start, shift, new.len()),
            });
            shift += new.len() as isize - old.len() as isize;
        }
        // From the end, so that the places before it stay as they are.
        for (old, new) in self.0.into_iter().rev() {
            list.splice(old, new);
        }
        splices
    }
}

/// The range of `length` items from `start` on, moved by `shift`.
fn shifted(start: usize, shift: isize, length: usize) -> Range<usize> {
    let start = start.wrapping_add_signed(shift);
    start..start + length
}

/// Adds the items of `steps` that differ from those in `list` to
/// `replacements`, and moves the items of all steps in `kept` to where they will
/// be.
///
/// Returns the text whose glyphs changed while its item stayed the same.
/// `digests` are the new digests of all text.
fn replace_steps(
    list: &DisplayList,
    kept: &mut Kept,
    steps: Vec<RepaintedStep>,
    digests: &[Option<u64>],
    replacements: &mut Replacements,
) -> Vec<InlineKey> {
    let mut texts = Vec::new();
    let mut shift = 0;
    // How far the first item of the top layer moves.
    let mut top_shift = None;
    let mut steps = steps.into_iter().peekable();
    for (index, painted) in kept.painted.iter_mut().enumerate() {
        if index == kept.scene.top.steps {
            top_shift = Some(shift);
        }
        let old = painted.items.clone();
        let Some(step) = steps.next_if(|step| step.index == index) else {
            painted.items = shifted(old.start, shift, old.len());
            continue;
        };
        let new = step.items;
        painted.items = shifted(old.start, shift, new.len());
        painted.weight = step.weight;
        shift += new.len() as isize - old.len() as isize;
        // The place of a step without items may not be in the list, if its
        // group was left out.
        if old.is_empty() && new.is_empty() {
            continue;
        }
        if list.items[old.clone()] != new[..] {
            replacements.add(old, new);
        } else if let Some(Item::Text { inline, .. }) = new.first()
            && digests[inline.root.index()] != kept.digests[inline.root.index()]
        {
            texts.push(*inline);
        }
    }
    kept.top_items = kept
        .top_items
        .wrapping_add_signed(top_shift.unwrap_or(shift));
    texts
}

/// Adds the items of `top` to `replacements` if they differ from `old`, those of
/// the old top layer. Puts its clips and transforms into `list`, and its steps
/// into `kept`.
///
/// Returns where the clips and transforms start, if they differ from the old
/// ones.
fn replace_top_layer(
    list: &mut DisplayList,
    kept: &mut Kept,
    top: TopLayerPaint,
    old: Range<usize>,
    replacements: &mut Replacements,
) -> Option<(usize, usize)> {
    let start = kept.top_items;
    kept.painted.extend(top.painted.into_iter().map(|mut step| {
        step.items = step.items.start + start..step.items.end + start;
        step
    }));
    if list.items[old.clone()] != top.items[..] {
        replacements.add(old, top.items);
    }
    let (clips, transforms) = (kept.scene.top.clips, kept.scene.top.spaces);
    if list.clips[clips..] == top.clips[..] && list.transforms[transforms..] == top.transforms[..] {
        return None;
    }
    list.clips.truncate(clips);
    list.clips.extend(top.clips);
    list.transforms.truncate(transforms);
    list.transforms.extend(top.transforms);
    Some((clips, transforms))
}
