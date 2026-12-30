//! The part of a scene that belongs to the top layer: the open pickers, which
//! paint above the document.
//!
//! Its steps, spaces and clips are the last ones of the scene. When a picker
//! opens, closes or changes, only they are replaced.

use super::{
    BoxPlace, Scene,
    layering::{Layering, Unit},
};
use crate::layout::BoxId;

impl Scene<'_> {
    /// Finds the spaces and clips of the boxes in the top layer, after all
    /// others are found. `containers` holds the containing block of each
    /// out-of-flow box, by index.
    pub(super) fn place_top_layer(&mut self, containers: &[Option<BoxId>], scale: f32) {
        self.parts.top.clips = self.parts.clips.len();
        self.parts.top.spaces = self.parts.spaces.len();
        self.parts.top.boxes = self.top_layer_boxes();
        self.place_boxes(self.top_layer_roots(), containers, scale);
    }

    /// Adds the steps of the top layer. Each picker is a stacking context.
    pub(super) fn add_top_layer(&mut self) {
        for picker in self.top_layer_roots() {
            self.add_unit(Unit::Box(picker), true);
        }
    }

    /// Replaces the steps, spaces and clips of the top layer with those of the
    /// top layer that the box tree holds now.
    ///
    /// If nothing else changed, the scene is then the same as a new one.
    /// Returns `false` if that is not possible, because blocks split other
    /// inline elements than before.
    pub(in crate::paint) fn rebuild_top_layer(&mut self, scale: f32) -> bool {
        if self.parts.split_opacities.len() != self.boxes.split_elements().len() {
            return false;
        }
        self.remove_top_layer();
        let mut containers = vec![None; self.boxes.boxes.len()];
        for id in self.top_layer_boxes() {
            for &child in &self.boxes.get(id).hoisted {
                containers[child.index()] = Some(id);
            }
            self.parts.layerings[id.index()] = self.style_layering(Unit::Box(id));
        }
        self.place_top_layer(&containers, scale);
        self.add_top_layer();
        true
    }

    /// Removes all that the scene holds of the old top layer, and makes room
    /// for the boxes of the new one.
    fn remove_top_layer(&mut self) {
        let count = self.boxes.boxes.len();
        let parts = &mut self.parts;
        parts.steps.truncate(parts.top.steps);
        parts.clips.truncate(parts.top.clips);
        parts.spaces.truncate(parts.top.spaces);
        parts.places.resize(count, BoxPlace::default());
        parts.layerings.resize(count, Layering::Flow);
        let old = std::mem::take(&mut parts.top.boxes);
        parts.scrollbars.retain(|(id, _)| !old.contains(id));
        for id in old {
            if id.index() < count {
                parts.places[id.index()] = BoxPlace::default();
                parts.layerings[id.index()] = Layering::Flow;
            }
        }
    }

    /// The boxes of the open pickers.
    fn top_layer_roots(&self) -> Vec<BoxId> {
        self.boxes.top_layer.iter().map(|&(_, id)| id).collect()
    }

    /// The boxes of the open pickers and all boxes in them.
    fn top_layer_boxes(&self) -> Vec<BoxId> {
        let mut boxes = Vec::new();
        let mut stack = self.top_layer_roots();
        while let Some(id) = stack.pop() {
            boxes.push(id);
            stack.extend(&self.boxes.get(id).children);
        }
        boxes
    }
}
