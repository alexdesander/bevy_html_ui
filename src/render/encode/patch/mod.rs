//! Brings an [`Encoded`] up to date after a change of its display list,
//! without encoding all items again.
//!
//! The display list says with a [`ListChange`] what changed. Every part of
//! that has a cheap answer here:
//!
//! | Change | What is encoded again | File |
//! | --- | --- | --- |
//! | items, or the text behind them | those items | `splice` |
//! | transforms, as when content scrolls | the tables, and the blocks of moved text | `retransform` |
//! | opacities | the colors of what fades | `refade` |
//! | the clips and transforms of the top layer | those | this one |
//! | the debug highlight above pictures | the highlight | [`highlight`](super::highlight) |
//!
//! The result always equals that of [`encode`](super::encode). Where a change
//! has no cheap answer, [`patch`] says so.

mod edits;
mod refade;
mod retransform;
mod splice;

use super::{
    Encoded,
    highlight::patch_highlight,
    item::Encoder,
    tables::{replace_clips, transform_records},
};
use crate::{
    Document, ImageId,
    paint::{DisplayList, ListChange},
    render::text::GlyphCache,
};
use refade::refade;
use retransform::retransform;
use splice::splice_items;

/// Brings `encoded` up to date with the display list of `document`. The other
/// parameters are those of [`encode`](super::encode).
///
/// Returns whether that was possible. If not, `encoded` is in no usable state
/// and the document has to be encoded whole. This happens when
///
/// - the list was built anew, or `encoded` is not of the revision before;
/// - `hinting` is not what `encoded` was made with, and text may change;
/// - a group is a picture, and more changed than opacities or the highlight;
/// - items in a group that fades them one by one changed.
pub(crate) fn patch(
    encoded: &mut Encoded,
    document: &Document,
    glyphs: &mut GlyphCache,
    hinting: bool,
    images: &dyn Fn(ImageId) -> Option<ImageId>,
) -> bool {
    let list = document.display_list();
    let Some(change) = &list.change else {
        return false;
    };
    if change.from != encoded.revision
        || list.size != encoded.size
        || !patch_top_layer(encoded, list, change)
        || change.transforms && !retransform(encoded, list, hinting)
    {
        return false;
    }
    if change.opacities {
        let mut encoder = Encoder::new(document, glyphs, hinting, images);
        if !refade(encoded, &mut encoder) {
            return false;
        }
    }
    // Such an update can also replace items in place, as when a caret blinks.
    let only_moved_or_faded = (change.transforms || change.opacities) && change.splices.is_empty();
    let patched = only_moved_or_faded
        || patch_highlight(encoded, list, change, hinting)
        || splice_items(
            encoded,
            Encoder::new(document, glyphs, hinting, images),
            change,
        );
    if patched {
        encoded.revision = list.revision;
    }
    patched
}

/// Brings the clips and transforms up to date if the top layer has new ones.
/// Returns whether that was possible.
fn patch_top_layer(encoded: &mut Encoded, list: &DisplayList, change: &ListChange) -> bool {
    let Some((first_clip, _)) = change.appended else {
        return list.clips.len() == encoded.clips.len()
            && list.transforms.len() == encoded.transforms.len();
    };
    if !replace_clips(encoded, list, first_clip) {
        return false;
    }
    let transforms = transform_records(list);
    let changes = &mut encoded.changes.transforms;
    changes.truncate(transforms.len());
    changes.compare(0, &encoded.transforms, &transforms);
    encoded.transforms = transforms;
    true
}
