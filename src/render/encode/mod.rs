//! Turns a display list into the arrays that the GPU draws from.
//!
//! [`encode`] does this for a whole display list. [`patch()`] brings the result
//! up to date after a change, and encodes only the changed items again.
//!
//! # From a display list to pixels
//!
//! 1. Each item becomes *instances*: one quad for a fill, border, image or
//!    shadow, and one glyph instance for every glyph and decoration line of a
//!    text. The GPU draws an instance as a rectangle of two triangles, and the
//!    shader decides what each pixel of it shows.
//! 2. An instance names what it shares with others, or what only a few kinds
//!    need, by its index in a *table*.
//! 3. Consecutive instances that one draw call can draw are a [`Batch`]. The
//!    batches are in the order of the items, which is the painting order.
//! 4. A group that fades as one picture is drawn into a texture of its own
//!    first. A quad then shows that texture. [`groups`] plans these passes.
//!
//! | Field of [`Encoded`] | On the GPU | One entry | Read by |
//! | --- | --- | --- | --- |
//! | `quads` | vertex buffer | [`QuadInstance`], 80 bytes | `ui.wgsl` |
//! | `glyphs` | vertex buffer | [`GlyphInstance`], 64 bytes | `text.wgsl` |
//! | `clips` | table | [`ClipRecord`], 32 bytes | `ui.wgsl` |
//! | `transforms` | table | [`TransformRecord`], 48 bytes | `ui.wgsl` |
//! | `blocks` | table | [`BlockRecord`], 96 bytes, one per text item | `text.wgsl` |
//! | `data` | table | one word, see [`data`] | both |
//!
//! A table is a texture, because WebGL2 has no storage buffers. The outlines
//! and bitmaps of glyphs are not here. All documents share those, in the
//! [`GlyphCache`].
//!
//! # What a change uploads
//!
//! [`Encoded::changes`] notes for each array which entries differ from what
//! was last uploaded. The upload writes only those. An item that needs more or
//! fewer entries than before moves all entries after it, so these are written
//! again too.
//!
//! # Files
//!
//! | File | What it holds |
//! | --- | --- |
//! | `records` | the entries of the arrays, as the shaders read them |
//! | `data` | the words that only some quads and clips need |
//! | `batch` | which instances one draw call draws |
//! | `item`, `text` | encoding an item |
//! | `tables` | encoding clips, transforms and text blocks |
//! | `groups` | the groups that are pictures, and the passes that draw them |
//! | `highlight` | the debug highlight above such groups |
//! | `patch` | bringing the arrays up to date |
//! | `starts` | where the output of each item starts |
//! | `changes` | the entries that an upload has to write |
//! | `color`, `edges` | small conversions |

mod batch;
mod changes;
mod color;
mod data;
mod edges;
pub(crate) mod groups;
mod highlight;
mod item;
mod patch;
mod records;
mod starts;
mod tables;
#[cfg(test)]
pub(super) mod tests;
mod text;

pub(crate) use batch::{Batch, Sampling};
pub(crate) use patch::patch;
pub(crate) use records::{ClipRecord, QuadInstance, TransformRecord};

use std::ops::Range;

use crate::{
    Document, ImageId,
    paint::Item,
    render::text::{BlockRecord, GlyphCache, GlyphInstance},
};
use changes::EncodedChanges;
use groups::{GroupPass, Groups};
use highlight::PictureHighlight;
use item::Encoder;
use starts::{ItemStart, Spans};

/// A display list, ready to upload and draw.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Encoded {
    /// The size of the texture that the document is drawn into, in pixels.
    pub(crate) size: (u32, u32),
    /// The revision of the display list.
    pub(crate) revision: u64,

    // What is uploaded.
    pub(crate) quads: Vec<QuadInstance>,
    pub(crate) glyphs: Vec<GlyphInstance>,
    /// The clips of the display list. Each record includes the clips around
    /// it.
    pub(crate) clips: Vec<ClipRecord>,
    /// The transforms of the display list.
    pub(crate) transforms: Vec<TransformRecord>,
    /// One block for each text item that draws something. It maps pixels of
    /// the item's space to the document, and has the item's clip.
    pub(crate) blocks: Vec<BlockRecord>,
    /// The words that [`data`] describes.
    pub(crate) data: Vec<u32>,
    pub(crate) changes: EncodedChanges,

    // How it is drawn.
    /// The batches outside of the groups that are pictures.
    pub(crate) batches: Vec<Batch>,
    /// The passes to draw, in order. Empty if no group is a picture. Then one
    /// pass draws all `batches`.
    pub(crate) passes: Vec<GroupPass>,
    /// How large the textures for groups have to be. The first is for groups
    /// outside of all others, and each further one is for groups one level
    /// deeper.
    pub(crate) surfaces: Vec<(u32, u32)>,

    // What `patch` needs to know.
    /// Where the output of each item starts. `None` if items cannot be
    /// replaced, because a group is a picture or nothing was encoded.
    pub(crate) spans: Option<Spans>,
    /// The debug highlight, if a group is a picture.
    pub(crate) picture_highlight: Option<PictureHighlight>,
    /// The opacities of the display list.
    pub(crate) opacities: Vec<f32>,
    /// For each opacity, the quad that shows the picture of its group, or
    /// `u32::MAX` if no quad does.
    pub(crate) group_quads: Vec<u32>,
    /// The items that are drawn and whose groups fade them one by one, in the
    /// order of the display list.
    pub(crate) faded: Vec<FadedItem>,
}

/// An item that fades by itself, because a group around it is no picture.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct FadedItem {
    /// The index of the item in the display list.
    pub(crate) item: u32,
    pub(crate) quads: Range<u32>,
    pub(crate) glyphs: Range<u32>,
}

/// Encodes the whole display list of `document`.
///
/// `glyphs` prepares and keeps the glyphs of the text. `images` tells which
/// texture an image has. An image without one is left out.
///
/// With `hinting`, text is hinted at its size in pixels, rounded, if that is
/// 1 to [`MAX_HINTED_SIZE`](crate::render::text::MAX_HINTED_SIZE). The display
/// list has already put the baselines and decorations on whole pixels.
///
/// A document that is zero pixels wide or high encodes to nothing.
pub(crate) fn encode(
    document: &Document,
    glyphs: &mut GlyphCache,
    hinting: bool,
    images: &dyn Fn(ImageId) -> Option<ImageId>,
) -> Encoded {
    let list = document.display_list();
    let mut encoder = Encoder::new(document, glyphs, hinting, images);
    // Without this, text blocks would divide by zero.
    if list.size.0 == 0 || list.size.1 == 0 {
        return encoder.encoded;
    }
    tables::push_clips(&mut encoder.encoded, list, 0);
    encoder.encoded.transforms = tables::transform_records(list);
    let starts = encode_items(&mut encoder);
    let mut encoded = encoder.encoded;
    match starts {
        Some(items) => encoded.spans = Some(Spans { items, hinting }),
        None => highlight::replace_highlight(&mut encoded, list, hinting),
    }
    encoded.opacities.clone_from(&list.opacities);
    encoded.mark_all();
    encoded
}

/// Encodes all items, and returns where the output of each starts.
///
/// If a group is a picture, this returns `None` and leaves out the debug
/// highlight. The quads of pictures move to the end, so the output is then not
/// in the order of the items.
fn encode_items(encoder: &mut Encoder) -> Option<Vec<ItemStart>> {
    let list = encoder.list;
    let mut groups = Groups::new();
    let mut starts = Some(Vec::with_capacity(list.items.len() + 1));
    for (index, item) in list.items.iter().enumerate() {
        if starts.is_none() && index == list.items.len() - list.highlight {
            break;
        }
        let start = ItemStart::at(&encoder.encoded, groups.fade());
        if let Some(starts) = &mut starts {
            starts.push(start);
        }
        match item {
            Item::BeginGroup {
                opacity, picture, ..
            } => {
                if *picture {
                    starts = None;
                    groups.begin_picture(&mut encoder.encoded, *opacity, list);
                } else {
                    groups.begin_fading(*opacity, list);
                }
            }
            Item::EndGroup => groups.end(&mut encoder.encoded),
            _ => {
                encoder.item(item);
                groups.add(&mut encoder.encoded, index, &start, list, encoder.glyphs);
            }
        }
    }
    if let Some(starts) = &mut starts {
        starts.push(ItemStart::at(&encoder.encoded, 1.0));
    }
    groups.finish(&mut encoder.encoded, list.opacities.len());
    starts
}
