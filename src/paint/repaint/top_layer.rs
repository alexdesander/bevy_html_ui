//! Paints the whole top layer again, after pickers opened, closed or changed.

use super::Totals;
use crate::{
    image::Images,
    layout::{BoxId, LayoutChanges},
    paint::{
        Clip, DisplayList, Item, Transform,
        build::{Builder, list_clips},
        kept::{Kept, PaintedStep, StepsByBox},
        stacking::Scene,
    },
};

/// The top layer that was removed.
pub(super) struct OldTopLayer {
    boxes: Vec<BoxId>,
    /// How much its items counted toward the limit.
    pub(super) weight: usize,
}

impl OldTopLayer {
    /// What of `changed` is neither in this top layer nor in the new one of
    /// `scene`, which is painted again as a whole.
    pub(super) fn changes_outside(&self, changed: &LayoutChanges, scene: &Scene) -> LayoutChanges {
        let count = scene.boxes.boxes.len();
        let is_outside = |id: &BoxId| {
            id.index() < count && !self.boxes.contains(id) && !scene.parts.top.boxes.contains(id)
        };
        LayoutChanges {
            roots: changed.roots.iter().copied().filter(is_outside).collect(),
            boxes: changed.boxes.iter().copied().filter(is_outside).collect(),
            all: false,
            top_layer: false,
        }
    }
}

/// Finds the steps, spaces and clips of the new top layer of `scene`, and
/// removes from `kept` what it holds of the old one. `None` if a new build is
/// needed.
pub(super) fn replace_steps(
    list: &DisplayList,
    kept: &mut Kept,
    scene: &mut Scene,
    scale: f32,
) -> Option<OldTopLayer> {
    let parts = &scene.parts;
    let first_step = parts.top.steps;
    // Shadows add clips of their own at the end of the list, where those of the
    // new top layer have to go.
    if list.clips.len() != parts.clips.len()
        || list.transforms.len() != parts.spaces.len()
        || kept.painted[first_step..].iter().any(|step| step.in_group)
    {
        return None;
    }
    let old = OldTopLayer {
        boxes: parts.top.boxes.clone(),
        weight: kept.painted[first_step..]
            .iter()
            .map(|step| step.weight)
            .sum(),
    };
    if !scene.rebuild_top_layer(scale) {
        return None;
    }
    let count = scene.boxes.boxes.len();
    kept.painted.truncate(first_step);
    kept.digests.resize(count, None);
    for id in &old.boxes {
        if let Some(digest) = kept.digests.get_mut(id.index()) {
            *digest = None;
        }
    }
    kept.steps_by_box = StepsByBox::new(&scene.parts.steps, count);
    Some(old)
}

/// A top layer that was painted.
pub(super) struct TopLayerPaint {
    pub(super) items: Vec<Item>,
    /// What each of its steps painted. The items are counted from the start of
    /// `items`.
    pub(super) painted: Vec<PaintedStep>,
    /// Its clips, which are the last ones of the list.
    pub(super) clips: Vec<Clip>,
    /// Its transforms, which are the last ones of the list.
    pub(super) transforms: Vec<Transform>,
}

/// Paints the top layer of `scene`. `totals` are those of the rest of the list.
///
/// Returns it with the totals of the whole list. `None` if it has a group, which
/// would need a place among the kept groups, or if the list is full.
pub(super) fn paint(
    list: &DisplayList,
    scene: &Scene,
    images: &Images,
    scale: f32,
    totals: Totals,
) -> Option<(TopLayerPaint, Totals)> {
    let top = &scene.parts.top;
    let old_clips = list.clips[..top.clips].iter().copied();
    let old_transforms = list.transforms[..top.spaces].iter().copied();
    let list = DisplayList {
        size: list.size,
        clips: old_clips
            .chain(list_clips(scene, top.clips, scale))
            .collect(),
        transforms: old_transforms
            .chain(scene.parts.transforms().skip(top.spaces))
            .collect(),
        ..DisplayList::default()
    };
    let Totals { digests, weight } = totals;
    let mut builder = Builder::new(scene, images, scale, list, digests, weight);
    let mut painted = Vec::new();
    builder.steps(&scene.parts.steps[top.steps..], &mut painted);
    let mut finished = builder.finish();
    if finished.list.cut || !finished.groups.is_empty() {
        return None;
    }
    let paint = TopLayerPaint {
        items: finished.list.items,
        painted,
        clips: finished.list.clips.split_off(top.clips),
        transforms: finished.list.transforms.split_off(top.spaces),
    };
    let totals = Totals {
        digests: finished.digests,
        weight: finished.weight,
    };
    Some((paint, totals))
}
