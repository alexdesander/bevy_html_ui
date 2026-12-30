//! Encodes the clips and transforms of a display list, and the blocks of its
//! text.

use glam::{Mat2, Vec2};

use super::{
    ClipRecord, Encoded, TransformRecord,
    data::push_link,
    edges::{edges, intersection},
    records::Shape,
};
use crate::{
    paint::{Clip, DisplayList, Transform},
    render::text::{BlockRecord, NO_CLIP},
};

/// The transform with this index, if there is one.
#[inline]
pub(super) fn transform_at(list: &DisplayList, index: Option<u32>) -> Option<Transform> {
    list.transforms.get(index? as usize).copied()
}

/// All transforms of `list`.
pub(super) fn transform_records(list: &DisplayList) -> Vec<TransformRecord> {
    list.transforms
        .iter()
        .map(|transform| TransformRecord {
            forward: transform.0,
            inverse: inverse_of(*transform).0,
        })
        .collect()
}

/// The inverse, or the identity for a transform without one. No item or clip
/// names such a transform.
fn inverse_of(transform: Transform) -> Transform {
    transform.inverse().unwrap_or(Transform::IDENTITY)
}

/// Adds the clips of `list` from the index `from` on. Those before are in
/// `encoded` already. A clip comes after all clips around it.
pub(super) fn push_clips(encoded: &mut Encoded, list: &DisplayList, from: usize) {
    encoded.clips.reserve(list.clips.len());
    for clip in &list.clips[from..] {
        let around = clip
            .parent
            .and_then(|parent| encoded.clips.get(parent as usize))
            .copied()
            .unwrap_or(ClipRecord::NONE);
        let transform = transform_at(list, clip.transform).unwrap_or(Transform::IDENTITY);
        let record = if is_pixel_rectangle(clip, transform) {
            let rect = edges(transform.bounds(clip.rect));
            ClipRecord::new(intersection(rect, around.rect), around.chain)
        } else {
            let shape = Shape::new(clip.rect, &clip.radii);
            let inverse = inverse_of(transform);
            let chain = push_link(&mut encoded.data, shape, inverse, around.chain);
            ClipRecord::new(around.rect, chain)
        };
        encoded.clips.push(record);
    }
}

/// Whether `clip`, under its `transform`, is a rectangle of whole pixels of
/// the document. Any other clip is a link of a chain.
fn is_pixel_rectangle(clip: &Clip, transform: Transform) -> bool {
    clip.radii.is_zero() && transform.keeps_pixels()
}

/// Replaces the clips from the index `from` on with those of `list`. The clips
/// before are the same in both.
///
/// Returns whether that was possible. It is not if an old or a new one of them
/// has a chain. The words of chains come before those of all items, so more or
/// fewer of them would move the words of every item.
pub(super) fn replace_clips(encoded: &mut Encoded, list: &DisplayList, from: usize) -> bool {
    let (Some(old), Some(new)) = (encoded.clips.get(from..), list.clips.get(from..)) else {
        return false;
    };
    let plain = |clip: &Clip| {
        let transform = transform_at(list, clip.transform).unwrap_or(Transform::IDENTITY);
        is_pixel_rectangle(clip, transform)
    };
    if old.iter().any(|record| record.chain != 0) || !new.iter().all(plain) {
        return false;
    }
    let old = encoded.clips.split_off(from);
    push_clips(encoded, list, from);
    let new = &encoded.clips[from..];
    encoded.changes.clips.truncate(encoded.clips.len());
    encoded.changes.clips.compare(from, &old, new);
    // A plain clip still takes over the chain of a clip around it.
    new.iter().all(|record| record.chain == 0)
}

/// The block of a text item with this `clip` and `transform`. `clips` are the
/// encoded clips of `list`.
#[inline]
pub(super) fn block_record(
    list: &DisplayList,
    clips: &[ClipRecord],
    clip: Option<u32>,
    transform: Option<u32>,
) -> BlockRecord {
    let [a, b, c, d, e, f] = transform_at(list, transform)
        .unwrap_or(Transform::IDENTITY)
        .0;
    let clip = clip.and_then(|index| clips.get(index as usize));
    let viewport = Vec2::new(list.size.0 as f32, list.size.1 as f32);
    let matrix = Mat2::from_cols(Vec2::new(a, b), Vec2::new(c, d));
    BlockRecord {
        clip_pixels: clip.map_or(NO_CLIP, |clip| clip.rect),
        ..BlockRecord::screen(viewport, Vec2::new(e, f), matrix)
    }
}
