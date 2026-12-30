//! The texture atlas of bitmap glyphs.
//!
//! The atlas is a stack of pages of [`ATLAS_PAGE_SIZE`]² texels with
//! [`ATLAS_MIP_LEVELS`] mip levels. An image gets a *cell* in a page and stays
//! there, nothing is ever evicted.
//!
//! Sampling must not mix two images, not even at the smallest mip level. So
//! cells start on multiples of [`ATLAS_ALIGNMENT`] texels, are padded with
//! transparent texels to such a multiple, and are [`ATLAS_GUTTER`] transparent
//! texels apart. Then every texel of every level belongs to one cell or to a
//! gutter.
//!
//! | File | What it does |
//! | --- | --- |
//! | `page` | finds a place for a cell |
//! | `mip_levels` | pads and scales an image |

mod mip_levels;
mod page;
#[cfg(test)]
pub(super) mod tests;

use std::vec::Drain;

pub(super) use mip_levels::mip_levels;
use page::Page;

/// The width and height of an atlas page, in texels.
pub(crate) const ATLAS_PAGE_SIZE: u32 = 1024;

/// The number of mip levels of an atlas page, the full size included.
pub(crate) const ATLAS_MIP_LEVELS: u32 = 4;

/// The most pages an atlas opens.
pub(crate) const MAX_ATLAS_PAGES: u32 = 16;

/// What the positions and sizes of cells are multiples of, in texels: one
/// texel at the smallest mip level.
const ATLAS_ALIGNMENT: u32 = 1 << (ATLAS_MIP_LEVELS - 1);

/// The fewest transparent texels between a cell and the next one to its right
/// or below it, and between the edges of a page and its cells.
const ATLAS_GUTTER: u32 = ATLAS_ALIGNMENT;

/// Where an image is in the atlas: its top-left texel and its size without
/// padding, in texels of mip level 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AtlasRegion {
    pub(crate) page: u32,
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// Texels to copy into one mip level of an atlas page: a whole cell with its
/// padding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AtlasUpload {
    pub(crate) page: u32,
    pub(crate) level: u32,
    /// The top-left texel of the cell and its size, in texels of `level`.
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Premultiplied, sRGB-encoded RGBA, 4 bytes per texel, top row first.
    pub(crate) pixels: Vec<u8>,
}

/// The pages of bitmap glyphs, and the texels that were not copied to the GPU
/// yet.
#[derive(Clone, Debug, Default)]
pub(crate) struct Atlas {
    pages: Vec<Page>,
    uploads: Vec<AtlasUpload>,
}

impl Atlas {
    /// How many pages are open. Pages open in order, from 0.
    pub(crate) fn page_count(&self) -> u32 {
        self.pages.len() as u32
    }

    /// Packs an image into the first page with room, and queues it with its
    /// mip levels for upload. If no page has room, it opens one.
    ///
    /// `rgba` is premultiplied, sRGB-encoded RGBA, 4 bytes per texel, top row
    /// first.
    ///
    /// Returns `None`, and changes nothing, if the image is empty or too large
    /// for a page, if `rgba` has the wrong length, or if all
    /// [`MAX_ATLAS_PAGES`] pages are full.
    pub(crate) fn insert(&mut self, width: u32, height: u32, rgba: &[u8]) -> Option<AtlasRegion> {
        let largest = ATLAS_PAGE_SIZE - 2 * ATLAS_GUTTER;
        if width == 0 || height == 0 || width > largest || height > largest {
            return None;
        }
        if rgba.len() != width as usize * height as usize * 4 {
            return None;
        }
        let (cell_width, cell_height) = (align(width), align(height));
        let (page, (x, y)) = self.place(cell_width, cell_height)?;
        for (level, pixels) in (0..).zip(mip_levels(width, height, rgba)) {
            self.uploads.push(AtlasUpload {
                page,
                level,
                x: x >> level,
                y: y >> level,
                width: cell_width >> level,
                height: cell_height >> level,
                pixels,
            });
        }
        Some(AtlasRegion {
            page,
            x,
            y,
            width,
            height,
        })
    }

    /// Finds a place for a cell: the page and the top-left texel.
    fn place(&mut self, width: u32, height: u32) -> Option<(u32, (u32, u32))> {
        for (index, page) in (0u32..).zip(&mut self.pages) {
            if let Some(position) = page.place(width, height) {
                return Some((index, position));
            }
        }
        if self.pages.len() == MAX_ATLAS_PAGES as usize {
            return None;
        }
        let mut page = Page::default();
        let position = page.place(width, height)?;
        self.pages.push(page);
        Some((self.pages.len() as u32 - 1, position))
    }

    /// Takes the uploads queued since the last call, in the order of
    /// insertion.
    pub(crate) fn drain_uploads(&mut self) -> Drain<'_, AtlasUpload> {
        self.uploads.drain(..)
    }
}

/// Rounds a size up to that of its cell.
fn align(size: u32) -> u32 {
    size.next_multiple_of(ATLAS_ALIGNMENT)
}
