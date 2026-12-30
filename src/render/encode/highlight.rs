//! The debug highlight of a document in which a group is a picture.
//!
//! In such a document the output of single items cannot be replaced. The
//! highlight is the exception, because it changes with every move of the
//! pointer. Its quads are the last of all, even after those of the pictures,
//! and they are a batch of their own at the end of the last pass.

use super::{Batch, Encoded, QuadInstance, color::encoded_color, records::Shape};
use crate::paint::{DisplayList, Item, ListChange};

/// The debug highlight that an [`Encoded`] has.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct PictureHighlight {
    /// How many quads it has, one for each of its items.
    quads: usize,
    /// Whether the text was encoded with hinting.
    hinting: bool,
}

/// Brings the highlight up to date if nothing else changed. Returns whether it
/// did.
pub(super) fn patch_highlight(
    encoded: &mut Encoded,
    list: &DisplayList,
    change: &ListChange,
    hinting: bool,
) -> bool {
    let Some(old) = encoded.picture_highlight else {
        return false;
    };
    if old.hinting != hinting || !only_highlight_changed(old, list, change) {
        return false;
    }
    let first = encoded.quads.len() - old.quads;
    encoded.changes.quads.add(first..first + list.highlight);
    replace_highlight(encoded, list, hinting);
    encoded.changes.quads.truncate(encoded.quads.len());
    true
}

fn only_highlight_changed(old: PictureHighlight, list: &DisplayList, change: &ListChange) -> bool {
    let first = list.items.len() - list.highlight;
    let [splice] = change.splices.as_slice() else {
        return false;
    };
    change.appended.is_none()
        && change.texts.is_empty()
        && splice.new == (first..list.items.len())
        && splice.old == (first..first + old.quads)
        && list.highlight + old.quads > 0
}

/// Removes the highlight that `encoded` has, and adds that of `list`.
pub(super) fn replace_highlight(encoded: &mut Encoded, list: &DisplayList, hinting: bool) {
    if let Some(old) = encoded.picture_highlight
        && old.quads != 0
    {
        encoded.quads.truncate(encoded.quads.len() - old.quads);
        encoded.batches.pop();
        if let Some(batches) = last_batches(encoded) {
            batches.pop();
        }
    }
    encoded.picture_highlight = Some(PictureHighlight {
        quads: list.highlight,
        hinting,
    });
    if list.highlight == 0 {
        return;
    }
    let first = encoded.quads.len() as u32;
    for item in &list.items[list.items.len() - list.highlight..] {
        if let Item::Fill {
            rect,
            radii,
            color,
            clip,
            transform,
            ..
        } = item
        {
            let shape = Shape::new(*rect, radii);
            encoded.quads.push(QuadInstance::fill(
                shape,
                encoded_color(*color),
                *clip,
                *transform,
            ));
        }
    }
    let batch = Batch::Quads {
        range: first..encoded.quads.len() as u32,
        image: None,
    };
    if let Some(batches) = last_batches(encoded) {
        batches.push(batch.clone());
    }
    encoded.batches.push(batch);
}

/// The batches that are drawn last, if there are passes.
fn last_batches(encoded: &mut Encoded) -> Option<&mut Vec<Batch>> {
    let segment = encoded.passes.last_mut()?.segments.last_mut()?;
    Some(&mut segment.batches)
}
