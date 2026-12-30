//! Batches: runs of instances that one draw call draws.

use std::ops::Range;

use super::{Encoded, QuadInstance};
use crate::{
    ImageId,
    paint::{Item, Paint},
};

/// Consecutive instances of one kind.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Batch {
    /// A range of [`Encoded::quads`]. A draw call can use only one image, so
    /// all quads that show an image show the same one.
    Quads {
        range: Range<u32>,
        image: Option<(ImageId, Sampling)>,
    },
    /// A range of [`Encoded::glyphs`].
    Glyphs(Range<u32>),
}

/// How an image is read between its pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sampling {
    /// Pixels keep hard edges.
    Pixelated,
    /// Pixels blend into each other. Along an axis that repeats, the pixels at
    /// one end of the image also blend with those at the other end.
    Smooth { repeat_x: bool, repeat_y: bool },
}

/// The texture that `item` shows and how it is read. `None` if it is no image,
/// or if `images` has no texture for it.
pub(super) fn image_of(
    item: &Item,
    images: &dyn Fn(ImageId) -> Option<ImageId>,
) -> Option<(ImageId, Sampling)> {
    let Item::Image {
        paint: Paint::Image { id, pixelated },
        tiling,
        source,
        ..
    } = item
    else {
        return None;
    };
    let image = images(*id)?;
    if *pixelated {
        return Some((image, Sampling::Pixelated));
    }
    let (repeat_x, repeat_y) = tiling.repeat;
    let (space_x, space_y) = tiling.spacing;
    // Only whole images without gaps continue into each other.
    let seamless = source.is_none() && !(repeat_x && space_x > 0.0 || repeat_y && space_y > 0.0);
    let sampling = Sampling::Smooth {
        repeat_x: repeat_x && seamless,
        repeat_y: repeat_y && seamless,
    };
    Some((image, sampling))
}

impl Encoded {
    /// Adds a quad that shows no image.
    #[inline]
    pub(super) fn push_quad(&mut self, quad: QuadInstance) {
        self.push_image_quad(quad, None);
    }

    /// Adds a quad that shows `image`.
    #[inline]
    pub(super) fn push_image_quad(
        &mut self,
        quad: QuadInstance,
        image: Option<(ImageId, Sampling)>,
    ) {
        let index = self.quads.len() as u32;
        self.quads.push(quad);
        self.batch_quads(index..index + 1, image);
    }

    /// Adds the quads `range`, which follow those of the last batch of quads,
    /// to the batches.
    #[inline]
    pub(super) fn batch_quads(&mut self, range: Range<u32>, image: Option<(ImageId, Sampling)>) {
        match self.batches.last_mut() {
            Some(Batch::Quads {
                range: last,
                image: last_image,
            }) if *last_image == image => last.end = range.end,
            _ => self.batches.push(Batch::Quads { range, image }),
        }
    }

    /// Adds the glyphs `range`, which follow those of the last batch of
    /// glyphs, to the batches.
    #[inline]
    pub(super) fn batch_glyphs(&mut self, range: Range<u32>) {
        match self.batches.last_mut() {
            Some(Batch::Glyphs(last)) => last.end = range.end,
            _ => self.batches.push(Batch::Glyphs(range)),
        }
    }
}
