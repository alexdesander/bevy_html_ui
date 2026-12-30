//! Color bitmap glyphs, from the sbix and CBDT tables.
//!
//! A font holds the image of a glyph in several sizes, called strikes.
//! [`prepare_bitmap`] takes the largest that is usable, packs it into the
//! [`Atlas`] and describes it with a bitmap blob.
//!
//! | File | What it does |
//! | --- | --- |
//! | `placement` | checks the size of the image and says what it covers |
//! | `decode` | PNG and BGRA images to premultiplied RGBA |

mod decode;
mod placement;
#[cfg(test)]
mod tests;

use skrifa::{
    FontRef, GlyphId,
    bitmap::{BitmapData, BitmapFormat, BitmapGlyph, BitmapStrikes},
};

use super::{
    ATLAS_PAGE_SIZE, Atlas, GlyphData, GlyphError,
    atlas::AtlasRegion,
    format::{BITMAP, BITMAP_BLOB_WORDS, BITMAP_PAGE_SHIFT},
};
use decode::{convert_bgra, decode_png, png_size};
use placement::placement;

/// The most texels the image of a glyph may have on each side. Strikes with
/// larger images are not used.
const MAX_BITMAP_SIZE: u32 = 256;

/// The most strikes of a font that are examined for a glyph, in table order.
const MAX_BITMAP_STRIKES: usize = 32;

/// Prepares the color bitmap of a glyph.
///
/// It takes the usable strike with the largest ppem among the first
/// [`MAX_BITMAP_STRIKES`]. A strike is usable if its ppem and placement are
/// sane and its image can be decoded and is at most [`MAX_BITMAP_SIZE`] texels
/// on each side. The image goes into `atlas`, and a bitmap blob into `data`,
/// whose offset is returned.
///
/// Returns `None` when the glyph has no color bitmap. Monochrome bitmaps (the
/// EBDT table, or masks in CBDT) are none.
///
/// # Errors
/// - [`GlyphError::Bitmap`] when the glyph has color bitmaps but none is
///   usable, with the reason of the largest.
/// - [`GlyphError::AtlasFull`] when the atlas has no room.
pub(crate) fn prepare_bitmap(
    font: &FontRef,
    glyph: GlyphId,
    atlas: &mut Atlas,
    data: &mut GlyphData,
) -> Result<Option<u32>, GlyphError> {
    let Some(image) = largest_usable(font, glyph)? else {
        return Ok(None);
    };
    let region = atlas
        .insert(image.width, image.height, &image.rgba)
        .ok_or(GlyphError::AtlasFull)?;
    data.push_bitmap(&blob(image.rectangle, region)).map(Some)
}

/// An image that can be drawn.
struct PlacedImage {
    /// What it covers in em, y up: min.x, min.y, max.x, max.y.
    rectangle: [f32; 4],
    width: u32,
    height: u32,
    /// Premultiplied in linear light, sRGB-encoded, top row first.
    rgba: Vec<u8>,
}

/// The image of the largest usable strike of a glyph, `None` if it has no
/// color bitmap, or the reason why the largest strike is not usable if none
/// is.
fn largest_usable(font: &FontRef, glyph: GlyphId) -> Result<Option<PlacedImage>, GlyphError> {
    let strikes = [BitmapFormat::Sbix, BitmapFormat::Cbdt]
        .into_iter()
        .find_map(|format| BitmapStrikes::with_format(font, format));
    let Some(strikes) = strikes else {
        return Ok(None);
    };
    let mut bitmaps: Vec<BitmapGlyph> = strikes
        .iter()
        .take(MAX_BITMAP_STRIKES)
        .filter_map(|strike| strike.get(glyph))
        .filter(|bitmap| !matches!(bitmap.data, BitmapData::Mask(_)))
        .collect();
    bitmaps.sort_by(|a, b| b.ppem_y.total_cmp(&a.ppem_y));

    let mut refused = None;
    for bitmap in &bitmaps {
        match place_and_decode(font, bitmap) {
            Ok(image) => return Ok(Some(image)),
            Err(error) => {
                refused.get_or_insert(error);
            }
        }
    }
    refused.map_or(Ok(None), Err)
}

/// Places the image of a strike and decodes it, unless its size or its
/// placement is unusable.
fn place_and_decode(font: &FontRef, bitmap: &BitmapGlyph) -> Result<PlacedImage, GlyphError> {
    match bitmap.data {
        BitmapData::Png(bytes) => {
            let (width, height) = png_size(bytes)?;
            Ok(PlacedImage {
                rectangle: placement(font, bitmap, width, height)?,
                width,
                height,
                rgba: decode_png(bytes)?,
            })
        }
        BitmapData::Bgra(bytes) => {
            let (width, height) = (bitmap.width, bitmap.height);
            Ok(PlacedImage {
                rectangle: placement(font, bitmap, width, height)?,
                width,
                height,
                rgba: convert_bgra(bytes, width, height)?,
            })
        }
        // Never reached: the caller passes over masks.
        BitmapData::Mask(_) => Err(GlyphError::Bitmap("the image is a monochrome mask")),
    }
}

/// The blob of an image that covers `rectangle` in em and is at `region` in
/// the atlas.
fn blob(rectangle: [f32; 4], region: AtlasRegion) -> [u32; BITMAP_BLOB_WORDS] {
    let [min_x, min_y, max_x, max_y] = rectangle;
    let page = ATLAS_PAGE_SIZE as f32;
    // From em to normalized atlas coordinates: the rectangle onto the image,
    // whose top row (max y) comes first.
    let scale_x = region.width as f32 / (page * (max_x - min_x));
    let scale_y = -(region.height as f32) / (page * (max_y - min_y));
    let offset_x = region.x as f32 / page - min_x * scale_x;
    let offset_y = region.y as f32 / page - max_y * scale_y;
    let mut blob = [0; BITMAP_BLOB_WORDS];
    blob[0] = BITMAP | region.page << BITMAP_PAGE_SHIFT;
    for (word, value) in blob[2..].iter_mut().zip([
        min_x, min_y, max_x, max_y, scale_x, scale_y, offset_x, offset_y,
    ]) {
        *word = value.to_bits();
    }
    blob
}
