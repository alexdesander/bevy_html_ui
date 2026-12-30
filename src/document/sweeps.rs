//! The indeterminate `<progress>` elements in the default look, whose moving
//! part follows the scene time.

use std::time::Duration;

use crate::{
    layout::{BoxId, BoxTree},
    paint,
    style::Styles,
};

/// The boxes with a moving part, as of the last paint.
#[derive(Default)]
pub(super) struct Sweeps {
    boxes: Vec<BoxId>,
    /// The scene time that they were painted at.
    pub(super) painted_at: Duration,
}

impl Sweeps {
    pub(super) fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    /// The boxes to paint again because the scene time is another one than at
    /// the last paint.
    pub(super) fn moved(&mut self, time: Duration, boxes: &BoxTree, styles: &Styles) -> &[BoxId] {
        if self.boxes.is_empty() || time == self.painted_at {
            return &[];
        }
        self.boxes.retain(|&id| paint::sweeps(boxes, styles, id));
        &self.boxes
    }

    /// Finds the boxes among all of `boxes`.
    pub(super) fn find(&mut self, boxes: &BoxTree, styles: &Styles) {
        self.boxes = (0..boxes.boxes.len())
            .filter_map(BoxId::from_index)
            .filter(|&id| paint::sweeps(boxes, styles, id))
            .collect();
    }

    /// Looks again at the boxes `changed` only.
    pub(super) fn update(&mut self, changed: &[BoxId], boxes: &BoxTree, styles: &Styles) {
        for &id in changed {
            let sweeps = paint::sweeps(boxes, styles, id);
            match self.boxes.iter().position(|&known| known == id) {
                Some(at) if !sweeps => {
                    self.boxes.swap_remove(at);
                }
                None if sweeps => self.boxes.push(id),
                _ => {}
            }
        }
    }
}
