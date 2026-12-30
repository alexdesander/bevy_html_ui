//! Applies changed transforms, as when content scrolls or moves.
//!
//! The items stay the same, because they are in pixels of their own space.

use crate::{
    paint::{DisplayList, Item, Transform},
    render::encode::{
        Encoded, TransformRecord,
        starts::Spans,
        tables::{block_record, push_clips, transform_records},
    },
};

/// Brings the transforms, the clips and the text blocks of `encoded` up to
/// date with `list`, which differs only in its transforms.
///
/// Returns whether that was possible. It is not if text would be hinted or
/// snapped to whole pixels differently, or if a clip becomes or stops being a
/// plain rectangle.
pub(super) fn retransform(encoded: &mut Encoded, list: &DisplayList, hinting: bool) -> bool {
    if encoded
        .spans
        .as_ref()
        .is_none_or(|spans| spans.hinting != hinting)
    {
        return false;
    }
    let transforms = transform_records(list);
    if snaps_differently(&transforms, &encoded.transforms) {
        return false;
    }
    let mut clips = Encoded::default();
    push_clips(&mut clips, list, 0);
    if !same_chains(&clips, encoded) || clips.data.len() > encoded.data.len() {
        return false;
    }

    let changes = &mut encoded.changes;
    changes.data.compare(0, &encoded.data, &clips.data);
    changes.clips.compare(0, &encoded.clips, &clips.clips);
    changes
        .transforms
        .compare(0, &encoded.transforms, &transforms);
    // The words of the clips are the first of all.
    encoded.data[..clips.data.len()].copy_from_slice(&clips.data);
    encoded.clips = clips.clips;
    encoded.transforms = transforms;
    patch_blocks(encoded, list);
    true
}

/// Whether one of the transforms starts or stops keeping whole pixels. Text is
/// hinted and snapped only under a transform that does.
fn snaps_differently(new: &[TransformRecord], old: &[TransformRecord]) -> bool {
    let keeps_pixels = |record: &TransformRecord| Transform(record.forward).keeps_pixels();
    new.iter()
        .zip(old)
        .any(|(new, old)| keeps_pixels(new) != keeps_pixels(old))
}

/// Whether the clips of both have their words at the same places.
fn same_chains(a: &Encoded, b: &Encoded) -> bool {
    a.clips
        .iter()
        .map(|clip| clip.chain)
        .eq(b.clips.iter().map(|clip| clip.chain))
}

/// Brings the blocks of the text up to date with the transforms and clips.
fn patch_blocks(encoded: &mut Encoded, list: &DisplayList) {
    let Some(Spans { items: starts, .. }) = &encoded.spans else {
        return;
    };
    for (item, pair) in list.items.iter().zip(starts.windows(2)) {
        let Item::Text {
            clip, transform, ..
        } = item
        else {
            continue;
        };
        // Text without ink has no block.
        if pair[0].blocks == pair[1].blocks {
            continue;
        }
        let index = pair[0].blocks as usize;
        let new = block_record(list, &encoded.clips, *clip, *transform);
        if let Some(block) = encoded.blocks.get_mut(index)
            && *block != new
        {
            *block = new;
            encoded.changes.blocks.add_index(index);
        }
    }
}
