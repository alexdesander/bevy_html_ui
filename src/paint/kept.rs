//! What is kept of a display list after it was built, to update it without a
//! new build.
//!
//! From the cheapest to the most expensive way:
//!
//! 1. [`Kept::rescroll`] and [`Kept::retable`] change only the tables of
//!    transforms and opacities.
//! 2. [`repaint`](super::repaint()) paints the steps of the changed boxes
//!    again.
//! 3. [`build`](super::build()) builds the list anew. The others return `None`
//!    where that is needed.

use std::{ops::Range, sync::OnceLock};

use super::{
    DisplayList, Item, ListChange, Transform,
    hit::HitGrid,
    stacking::{KeptScene, Scene, SceneParts, Step},
};
use crate::{
    Dom, Owner,
    layout::{BoxId, BoxTree},
    style::Styles,
};

/// The record of how a display list was painted: its scene, and what each step
/// of the scene added to it.
pub(crate) struct Kept {
    pub(super) scene: SceneParts,
    /// Finds the steps near a point. It is built by the first hit test.
    pub(super) grid: OnceLock<HitGrid>,
    /// By step.
    pub(super) painted: Vec<PaintedStep>,
    pub(super) steps_by_box: StepsByBox,
    /// By box, the digest of the text of an inline root that has a text item.
    pub(super) digests: Vec<Option<u64>>,
    /// How much the items count toward
    /// [`MAX_PAINT_ITEMS`](crate::limits::MAX_PAINT_ITEMS).
    pub(super) weight: usize,
    /// The groups in the order of their steps.
    pub(super) groups: Vec<PaintedGroup>,
    /// Where the items of the top layer start. They are the last ones, except
    /// for the debug highlight.
    pub(super) top_items: usize,
}

/// What a step added to the display list.
#[derive(Clone, Default)]
pub(super) struct PaintedStep {
    /// Its items. The range means nothing if a group around them was left out.
    pub(super) items: Range<usize>,
    /// How much they count toward the limit of items.
    pub(super) weight: usize,
    /// Whether it added a clip.
    pub(super) adds_clip: bool,
    pub(super) in_group: bool,
    /// Whether it painted at all. It did not in a hidden group or space, and
    /// neither do the steps that start and end groups.
    pub(super) shown: bool,
}

/// A group as it was painted.
pub(super) struct PaintedGroup {
    /// The two numbers of its [`Step::BeginGroup`].
    pub(super) id: BoxId,
    pub(super) span: u32,
    /// How much of it showed.
    pub(super) opacity: Option<f32>,
    /// Which of [`DisplayList::opacities`] says so. `None` if the group was
    /// hidden.
    pub(super) index: Option<u32>,
}

/// The steps of a scene, listed by box.
pub(super) struct StepsByBox {
    /// Where the steps of each box start in `steps`, and at the end where those
    /// of the last box end.
    starts: Vec<u32>,
    /// The indices of the steps of all boxes, one box after the other, those of
    /// the same box in painting order.
    steps: Vec<u32>,
}

impl StepsByBox {
    /// Lists `steps`, which belong to `count` boxes.
    pub(super) fn new(steps: &[Step], count: usize) -> StepsByBox {
        let mut starts = vec![0_u32; count + 1];
        for step in steps {
            starts[step.owner().index() + 1] += 1;
        }
        for index in 1..starts.len() {
            starts[index] += starts[index - 1];
        }
        let mut next = starts.clone();
        let mut by_box = vec![0_u32; steps.len()];
        for (index, step) in steps.iter().enumerate() {
            let slot = &mut next[step.owner().index()];
            by_box[*slot as usize] = index as u32;
            *slot += 1;
        }
        StepsByBox {
            starts,
            steps: by_box,
        }
    }

    /// The indices of the steps of the box `id`.
    pub(super) fn of(&self, id: BoxId) -> &[u32] {
        let start = self.starts[id.index()] as usize;
        let end = self.starts[id.index() + 1] as usize;
        &self.steps[start..end]
    }
}

impl Kept {
    /// The scene that the list was painted from.
    pub(crate) fn scene(&self) -> &SceneParts {
        &self.scene
    }

    /// Takes the scene out, together with its document.
    /// [`Scene::into_parts`] has to go back into `self.scene`.
    pub(super) fn take_scene<'a>(
        &mut self,
        dom: &'a Dom,
        boxes: &'a BoxTree,
        styles: &'a Styles,
    ) -> Scene<'a> {
        Scene::from_parts(dom, boxes, styles, std::mem::take(&mut self.scene))
    }

    /// Moves the scrolled content of `list` to the scroll offsets that `boxes`
    /// holds. Only transforms change for that.
    ///
    /// Returns whether they changed. [`DisplayList::change`] then says so.
    /// `None` if content appears or disappears, which needs a new build.
    pub(crate) fn rescroll(
        &mut self,
        list: &mut DisplayList,
        boxes: &BoxTree,
        scale: f32,
    ) -> Option<bool> {
        let changed = self.scene.rescroll(boxes, scale)?;
        if changed {
            self.grid = OnceLock::new();
            list.transforms.clear();
            list.transforms.extend(self.scene.transforms());
            list.change = Some(ListChange {
                transforms: true,
                ..ListChange::since(list.revision)
            });
        }
        Some(changed)
    }

    /// Brings the transforms and opacities of `list` up to `styles`, after a
    /// restyling that changed nothing else.
    ///
    /// `owners` are the elements whose transform or opacity changed. Each must
    /// still be transformed or not as before, and its opacity must still be
    /// below 1 or not as before. `from` is the revision that
    /// [`DisplayList::change`] is relative to. A scroll since then stays in it.
    ///
    /// Returns whether anything changed, and whether a transform did. `None` if
    /// this needs a new build: a space or group would appear, disappear, show
    /// or hide, content would move within its space, or a shadow is snapped to
    /// the pixels of the document.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn retable(
        &mut self,
        list: &mut DisplayList,
        dom: &Dom,
        boxes: &BoxTree,
        styles: &Styles,
        scale: f32,
        owners: &[Owner],
        from: u64,
    ) -> Option<(bool, bool)> {
        let mut scene = self.take_scene(dom, boxes, styles);
        let moved_spaces = scene.update_transforms(owners, scale);
        let opacities = self.update_opacities(&scene, &list.opacities);
        self.scene = scene.into_parts();
        let (moved_spaces, opacities) = (moved_spaces?, opacities?);

        let moved = moved_spaces.contains(&true);
        if moved {
            let transforms: Vec<Transform> = self.scene.transforms().collect();
            if moves_snapped_shadow(list, &transforms, &moved_spaces) {
                return None;
            }
            let scene = KeptScene::new(dom, boxes, styles, &self.scene);
            let follows = self
                .grid
                .get_mut()
                .is_some_and(|grid| grid.follow(&scene, &moved_spaces, scale));
            if !follows {
                self.grid = OnceLock::new();
            }
            list.transforms = transforms;
        }
        let faded = opacities != list.opacities;
        list.opacities = opacities;
        if moved || faded {
            // A scroll or a blink of the caret since `from` stays in the
            // change.
            let change = match &mut list.change {
                Some(change) if change.from == from => change,
                change => change.insert(ListChange::since(from)),
            };
            change.transforms |= moved;
            change.opacities |= faded;
        }
        Some((moved || faded, moved))
    }

    /// The opacities of all groups in `scene`, given those they were painted
    /// with. `None` if a group appears, disappears, shows or hides.
    fn update_opacities(&mut self, scene: &Scene, old: &[f32]) -> Option<Vec<f32>> {
        let mut opacities = Some(old.to_vec());
        for group in &mut self.groups {
            let opacity = scene.group(group.id, group.span).map(|group| group.opacity);
            if opacity == group.opacity {
                continue;
            }
            // Less than that does not show, and 1 makes no group.
            let fades = |opacity: &f32| (f32::MIN_POSITIVE..1.0).contains(opacity);
            match (group.index, opacity.filter(fades), &mut opacities) {
                (Some(index), Some(opacity), Some(opacities)) => {
                    opacities[index as usize] = opacity;
                    group.opacity = Some(opacity);
                }
                _ => opacities = None,
            }
        }
        opacities
    }

    /// The grid that finds the steps of `scene` near a point. `scene` must be
    /// the scene that is kept here.
    pub(crate) fn grid(&self, scene: &KeptScene, scale: f32) -> &HitGrid {
        self.grid.get_or_init(|| HitGrid::new(scene, scale))
    }

    /// Takes the hit grid out before a [`repaint`](super::repaint()), which
    /// drops it. If nothing moved, [`keep_grid`](Self::keep_grid) puts it back.
    pub(crate) fn take_grid(&mut self) -> OnceLock<HitGrid> {
        std::mem::take(&mut self.grid)
    }

    /// Puts a grid back that [`take_grid`](Self::take_grid) took.
    pub(crate) fn keep_grid(&mut self, grid: OnceLock<HitGrid>) {
        self.grid = grid;
    }
}

/// Whether `list` has a shadow that was or would be snapped to the pixels of
/// the document in one of the spaces that are marked in `moved`. Such a shadow
/// changes when its space moves. `transforms` are the new transforms.
fn moves_snapped_shadow(list: &DisplayList, transforms: &[Transform], moved: &[bool]) -> bool {
    let snaps = |index: u32| {
        let index = index as usize;
        moved[index]
            && (transforms[index].snaps_shadows() || list.transforms[index].snaps_shadows())
    };
    list.items
        .iter()
        .any(|item| matches!(item, Item::Shadow { transform: Some(index), .. } if snaps(*index)))
}
