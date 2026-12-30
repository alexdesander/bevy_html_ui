//! Applies changed opacities, as when a group fades in.

use std::ops::Range;

use crate::{
    paint::Item,
    render::encode::{Encoded, FadedItem, item::Encoder},
};

/// How much shows of an item by itself, before and after the change.
#[derive(Clone, Copy)]
struct Fade {
    old: f32,
    new: f32,
}

impl Fade {
    const NONE: Fade = Fade { old: 1.0, new: 1.0 };
}

/// Brings the colors of what fades up to date with the display list of
/// `encoder`, which differs in its opacities and maybe in its transforms.
///
/// Returns whether that was possible. It is not if an item draws other quads
/// or glyphs than before.
pub(super) fn refade(encoded: &mut Encoded, encoder: &mut Encoder) -> bool {
    let list = encoder.list;
    if encoded.group_quads.len() != list.opacities.len()
        || encoded.opacities.len() != list.opacities.len()
    {
        return false;
    }
    let mut fade = Fade::NONE;
    // What `fade` is outside of each open group.
    let mut outside = Vec::new();
    // `encoded.faded` is in the order of the items. This is the first of them
    // that is still ahead.
    let mut next_faded = 0;
    for (index, item) in list.items.iter().enumerate() {
        if let Some(spans) = &mut encoded.spans
            && let Some(start) = spans.items.get_mut(index)
        {
            start.fade = fade.new;
        }
        match item {
            Item::BeginGroup {
                opacity, picture, ..
            } => {
                outside.push(fade);
                let index = *opacity as usize;
                if *picture {
                    fade_picture(encoded, index, list.opacities[index] * fade.new);
                    fade = Fade::NONE;
                } else {
                    fade.old *= encoded.opacities[index];
                    fade.new *= list.opacities[index];
                }
            }
            Item::EndGroup => fade = outside.pop().unwrap_or(Fade::NONE),
            _ if fade.old == fade.new => {}
            _ => {
                while encoded
                    .faded
                    .get(next_faded)
                    .is_some_and(|faded| (faded.item as usize) < index)
                {
                    next_faded += 1;
                }
                // An item in a picture that shows nothing is not drawn.
                let faded = encoded.faded.get(next_faded).cloned();
                if let Some(faded) = faded.filter(|faded| faded.item as usize == index)
                    && !fade_item(encoded, encoder, item, faded, fade.new)
                {
                    return false;
                }
            }
        }
    }
    encoded.opacities.clone_from(&list.opacities);
    true
}

/// Lets `shown` of a picture show. `opacity` is the index of its opacity.
fn fade_picture(encoded: &mut Encoded, opacity: usize, shown: f32) {
    // A picture that shows nothing has no quad.
    let index = encoded.group_quads[opacity] as usize;
    if let Some(quad) = encoded.quads.get_mut(index)
        && quad.color != [shown; 4]
    {
        quad.color = [shown; 4];
        encoded.changes.quads.add_index(index);
    }
}

/// Lets `shown` of an item show. The item is encoded again, because its full
/// colors are not kept. Returns `false` if it draws other quads or glyphs than
/// before.
fn fade_item(
    encoded: &mut Encoded,
    encoder: &mut Encoder,
    item: &Item,
    faded: FadedItem,
    shown: f32,
) -> bool {
    let first_quad = encoder.encoded.quads.len();
    let first_glyph = encoder.encoded.glyphs.len();
    encoder.item(item);
    let new_quads = &encoder.encoded.quads[first_quad..];
    let new_glyphs = &encoder.encoded.glyphs[first_glyph..];
    if new_quads.len() != faded.quads.len() || new_glyphs.len() != faded.glyphs.len() {
        return false;
    }
    let indices = |range: Range<u32>| range.start as usize..range.end as usize;
    for (index, new) in indices(faded.quads).zip(new_quads) {
        let color = new.color.map(|part| part * shown);
        if encoded.quads[index].color != color {
            encoded.quads[index].color = color;
            encoded.changes.quads.add_index(index);
        }
    }
    for (index, new) in indices(faded.glyphs).zip(new_glyphs) {
        let color = new.color.map(|part| part * shown);
        if encoded.glyphs[index].color != color {
            encoded.glyphs[index].color = color;
            encoded.changes.glyphs.add_index(index);
        }
    }
    true
}
