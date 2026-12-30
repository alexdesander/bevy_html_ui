//! Which pixels an item can change. The picture of a group is only as large as
//! what it holds.

use crate::{
    Rect,
    paint::{DisplayList, Item, Transform},
    render::{
        encode::{
            QuadInstance,
            edges::{Edges, NOTHING, edges, grown, intersection, union},
            tables::transform_at,
        },
        glyph,
        text::GlyphInstance,
    },
};

/// The x, y, width and height of the whole pixels around `bounds` that are in
/// a document of `size`. `None` if there are none.
pub(super) fn pixel_area(
    [left, top, right, bottom]: Edges,
    (width, height): (u32, u32),
) -> Option<[u32; 4]> {
    let within = |edge: f32, size: u32| edge.clamp(0.0, size as f32) as u32;
    let (left, top) = (within(left.floor(), width), within(top.floor(), height));
    let (right, bottom) = (within(right.ceil(), width), within(bottom.ceil(), height));
    (left < right && top < bottom).then(|| [left, top, right - left, bottom - top])
}

/// The rectangle of the document that `item` can draw in, for an item that was
/// encoded to `quads` and `instances`. `None` if it draws nothing. `words` are
/// those of the glyph data.
pub(super) fn shown_bounds(
    item: &Item,
    list: &DisplayList,
    quads: &[QuadInstance],
    instances: &[GlyphInstance],
    words: &[u32],
) -> Option<Edges> {
    let mut bounds = NOTHING;
    for quad in quads {
        bounds = union(bounds, quad.rect);
    }
    for instance in instances {
        bounds = union(bounds, glyph_bounds(instance, words));
    }
    if !(bounds[0] <= bounds[2] && bounds[1] <= bounds[3]) {
        return None;
    }
    let transform = transform_at(list, item.transform());
    if let Some(transform) = transform {
        bounds = transformed(transform, bounds);
    }
    // Glyphs and edges that are turned are smoothed into the pixels beside
    // them.
    if transform.is_some() || matches!(item, Item::Text { .. }) {
        bounds = grown(bounds, [1.0; 2]);
    }
    let shown = clipped(list, item, bounds);
    (shown[0] < shown[2] && shown[1] < shown[3]).then_some(shown)
}

/// The smallest rectangle around a glyph, in pixels of its block.
fn glyph_bounds(instance: &GlyphInstance, words: &[u32]) -> Edges {
    let [left, top, right, bottom] = glyph::bounds(&words[instance.glyph as usize..]);
    let mut bounds = NOTHING;
    for (x, y) in [(left, top), (right, top), (left, bottom), (right, bottom)] {
        let [x, y] =
            [0, 1].map(|axis| instance.origin[axis] + instance.x[axis] * x + instance.y[axis] * y);
        bounds = union(bounds, [x, y, x, y]);
    }
    bounds
}

/// The smallest rectangle around what `transform` makes of this one.
fn transformed(transform: Transform, [left, top, right, bottom]: Edges) -> Edges {
    edges(transform.bounds(Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }))
}

/// What the clips around `item` can leave of `shown`, in pixels of the
/// document. Round corners are not taken into account.
fn clipped(list: &DisplayList, item: &Item, mut shown: Edges) -> Edges {
    let clip_at = |index: Option<u32>| list.clips.get(index? as usize);
    let mut next = clip_at(item.clip());
    while let Some(clip) = next {
        let transform = transform_at(list, clip.transform);
        let rect = transform.map_or(clip.rect, |transform| transform.bounds(clip.rect));
        // The sides of a turned clip also cover a part of the pixels beside
        // its corners.
        let margin = match transform {
            Some(transform) if !transform.keeps_axes() => 1.0,
            _ => 0.0,
        };
        shown = intersection(shown, grown(edges(rect), [margin; 2]));
        next = clip_at(clip.parent);
    }
    shown
}
