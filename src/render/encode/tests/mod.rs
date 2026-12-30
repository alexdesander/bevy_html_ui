//! Tests of the encoding, by topic. What it looks like when drawn is tested in
//! [`gpu`](crate::render::gpu).

mod bindings;
mod clips;
mod groups;
mod highlight;
mod items;
mod patch;
mod shader_constants;
mod text;

use super::{changes::Ranges, *};
use crate::{
    Viewport,
    test_support::{LayOut, new_document},
};

/// Lays out and paints a document in a viewport of 800 by 600 CSS px. The font
/// is Ahem.
pub(crate) fn painted(css: &str, body: &str, scale: f32) -> Document {
    painted_in(css, body, (800.0, 600.0), scale)
}

/// Like [`painted`], in a viewport of `size` CSS px.
pub(crate) fn painted_in(
    css: &str,
    body: &str,
    (width, height): (f32, f32),
    scale: f32,
) -> Document {
    let viewport = Viewport {
        width,
        height,
        scale,
    };
    let mut document = new_document(css, body, viewport);
    document.paint();
    document
}

fn encoded(css: &str, body: &str) -> Encoded {
    let document = painted(
        &format!("body {{ margin: 0; font: 10px Ahem }} {css}"),
        body,
        1.0,
    );
    encode(&document, &mut GlyphCache::default(), true, &|_| None)
}

/// The first `count` words of the quad `index`, as numbers.
fn numbers(encoded: &Encoded, index: usize, count: usize) -> Vec<f32> {
    encoded.data[encoded.quads[index].data as usize..][..count]
        .iter()
        .map(|&word| f32::from_bits(word))
        .collect()
}

fn any_image(id: ImageId) -> Option<ImageId> {
    Some(id)
}

fn check_uploads(before: &Encoded, after: &Encoded) {
    fn check<T: PartialEq + std::fmt::Debug>(old: &[T], new: &[T], ranges: &Ranges) {
        let mut end = 0;
        for range in &ranges.0 {
            assert!(end <= range.start && range.start < range.end && range.end <= new.len());
            assert_eq!(old[end..range.start], new[end..range.start]);
            end = range.end;
        }
        if end < new.len() {
            assert_eq!(old[end..new.len()], new[end..]);
        }
    }
    let changes = after.changes();
    check(&before.quads, &after.quads, &changes.quads);
    check(&before.glyphs, &after.glyphs, &changes.glyphs);
    check(&before.data, &after.data, &changes.data);
    check(&before.clips, &after.clips, &changes.clips);
    check(&before.transforms, &after.transforms, &changes.transforms);
    check(&before.blocks, &after.blocks, &changes.blocks);
}

/// The first field in which a patched encoding differs from a whole one.
fn differences(patched: &Encoded, whole: &Encoded) -> String {
    let fields = [
        ("quads", patched.quads != whole.quads),
        ("data", patched.data != whole.data),
        ("clips", patched.clips != whole.clips),
        ("transforms", patched.transforms != whole.transforms),
        ("glyphs", patched.glyphs != whole.glyphs),
        ("blocks", patched.blocks != whole.blocks),
        ("batches", patched.batches != whole.batches),
        ("passes", patched.passes != whole.passes),
        ("spans", patched.spans != whole.spans),
        ("opacities", patched.opacities != whole.opacities),
        ("group quads", patched.group_quads != whole.group_quads),
        ("faded", patched.faded != whole.faded),
    ];
    let differ: Vec<&str> = fields
        .iter()
        .filter(|(_, differs)| *differs)
        .map(|(name, _)| *name)
        .collect();
    format!("the patched encoding differs from a whole one in {differ:?}")
}
