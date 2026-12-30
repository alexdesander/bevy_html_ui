//! A shelf packer: cells stand side by side on shelves, and the shelves fill
//! the page from top to bottom.

use super::{ATLAS_GUTTER, ATLAS_PAGE_SIZE};

/// The cells of one atlas page.
#[derive(Clone, Debug, Default)]
pub(super) struct Page {
    shelves: Vec<Shelf>,
}

/// A row of cells. It is as tall as its first cell.
#[derive(Clone, Debug)]
struct Shelf {
    y: u32,
    height: u32,
    /// Where the next cell starts.
    next_x: u32,
}

impl Page {
    /// Places a cell of an aligned size and returns its top-left texel, or
    /// `None` if there is no room.
    pub(super) fn place(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        // The lowest shelf that holds the cell wastes the least height.
        let shelf = self
            .shelves
            .iter_mut()
            .filter(|shelf| shelf.holds(width, height))
            .min_by_key(|shelf| shelf.height);
        let shelf = match shelf {
            Some(shelf) => shelf,
            None => self.open_shelf(height)?,
        };
        let position = (shelf.next_x, shelf.y);
        shelf.next_x += width + ATLAS_GUTTER;
        Some(position)
    }

    /// Opens a shelf below the last one, if the page has the height.
    fn open_shelf(&mut self, height: u32) -> Option<&mut Shelf> {
        let y = self
            .shelves
            .last()
            .map_or(ATLAS_GUTTER, |shelf| shelf.y + shelf.height + ATLAS_GUTTER);
        if y + height + ATLAS_GUTTER > ATLAS_PAGE_SIZE {
            return None;
        }
        self.shelves.push(Shelf {
            y,
            height,
            next_x: ATLAS_GUTTER,
        });
        self.shelves.last_mut()
    }
}

impl Shelf {
    fn holds(&self, width: u32, height: u32) -> bool {
        height <= self.height && self.next_x + width + ATLAS_GUTTER <= ATLAS_PAGE_SIZE
    }
}
