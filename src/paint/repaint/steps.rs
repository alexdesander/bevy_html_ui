//! Paints the steps of changed boxes and inline roots again.

use super::Totals;
use crate::{
    css::values::Image,
    image::Images,
    layout::{BoxId, InlineLayout, LayoutChanges},
    limits::MAX_PAINT_ITEMS,
    paint::{
        DisplayList, Item,
        build::{Builder, SingleStep},
        kept::Kept,
        stacking::Scene,
    },
};

/// A step that was painted again.
pub(super) struct RepaintedStep {
    /// Which step of the scene it is.
    pub(super) index: usize,
    pub(super) items: Vec<Item>,
    /// How much the items count toward [`MAX_PAINT_ITEMS`].
    pub(super) weight: usize,
}

/// Paints the steps of all that `changed` again, in painting order, and returns
/// them with the new totals of the list. `None` if a new build is needed.
///
/// `list` lends its clips and transforms, and has them back afterward.
pub(super) fn repaint(
    list: &mut DisplayList,
    kept: &Kept,
    scene: &Scene,
    images: &Images,
    scale: f32,
    changed: &LayoutChanges,
) -> Option<(Vec<RepaintedStep>, Totals)> {
    let owners = changed_owners(scene, changed)?;
    let mut digests = kept.digests.clone();
    for owner in &owners {
        if let Some(inline) = scene.boxes.inline(owner.id) {
            if has_split_element(scene, inline) {
                return None;
            }
            digests[owner.id.index()] = None;
        }
    }
    let steps = steps_of(&owners, kept, scene)?;

    let clips = list.clips.len();
    let lent = DisplayList {
        size: list.size,
        clips: std::mem::take(&mut list.clips),
        transforms: std::mem::take(&mut list.transforms),
        ..DisplayList::default()
    };
    let mut builder = Builder::new(scene, images, scale, lent, digests, 0);
    let repainted = paint_steps(&mut builder, steps, kept, scene);
    let finished = builder.finish();
    list.clips = finished.list.clips;
    list.clips.truncate(clips);
    list.transforms = finished.list.transforms;

    let (repainted, weight) = repainted?;
    let totals = Totals {
        digests: finished.digests,
        weight,
    };
    (weight <= MAX_PAINT_ITEMS).then_some((repainted, totals))
}

/// Paints `steps` again. Returns them with the new weight of the whole list.
/// `None` if one of them changes more than its own items.
fn paint_steps(
    builder: &mut Builder,
    steps: Vec<usize>,
    kept: &Kept,
    scene: &Scene,
) -> Option<(Vec<RepaintedStep>, usize)> {
    let mut repainted = Vec::with_capacity(steps.len());
    let mut total = kept.weight;
    for index in steps {
        let old = &kept.painted[index];
        if !old.shown {
            continue;
        }
        let SingleStep {
            items,
            weight,
            adds_clip,
        } = builder.single_step(scene.parts.steps[index]);
        // The number of items in a group decides whether it is a picture, and
        // whether it is in the list at all.
        let changes_group = old.in_group && items.len() != old.items.len();
        if old.adds_clip || adds_clip || changes_group {
            return None;
        }
        total = total - old.weight + weight;
        repainted.push(RepaintedStep {
            index,
            items,
            weight,
        });
    }
    Some((repainted, total))
}

/// A box or an inline root that changed.
struct ChangedOwner {
    id: BoxId,
    /// Whether the box itself changed. Otherwise only its inline content did.
    is_box: bool,
}

/// What `changed`, each box once, sorted by index. `None` if one of them
/// decides about more than its own steps, or no longer exists.
fn changed_owners(scene: &Scene, changed: &LayoutChanges) -> Option<Vec<ChangedOwner>> {
    let boxes = scene.boxes;
    let canvas = scene.parts.canvas;
    let canvas_box = canvas.and_then(|node| boxes.box_of(node));
    // The images of the canvas are placed in the box of the root element.
    let canvas_has_images = canvas
        .and_then(|node| scene.styles.get(node, None))
        .is_some_and(|style| style.rare.background_image.iter().any(Image::is_some));
    let exists = |id: BoxId| id.index() < boxes.boxes.len();
    let moves_canvas =
        |id: BoxId| Some(id) == canvas_box || (canvas_has_images && Some(id) == boxes.root());

    let mut owners = Vec::with_capacity(changed.boxes.len() + changed.roots.len());
    for &id in &changed.boxes {
        if !exists(id) || moves_canvas(id) || scene.clips_or_moves(id) {
            return None;
        }
        owners.push(ChangedOwner { id, is_box: true });
    }
    for &id in &changed.roots {
        if !exists(id) {
            return None;
        }
        owners.push(ChangedOwner { id, is_box: false });
    }
    // Where both changed, the entry of the box stays.
    owners.sort_unstable_by_key(|owner| (owner.id.index(), !owner.is_box));
    owners.dedup_by_key(|owner| owner.id);
    Some(owners)
}

/// Whether a block splits one of the elements in `inline`. Its background
/// images then go on in other inline roots.
fn has_split_element(scene: &Scene, inline: &InlineLayout) -> bool {
    let mut runs = inline.runs.iter();
    runs.any(|run| scene.boxes.inline_roots(run.node).len() > 1)
}

/// The indices of the steps of `owners` that paint something, in painting
/// order. `None` if a changed box makes a group.
fn steps_of(owners: &[ChangedOwner], kept: &Kept, scene: &Scene) -> Option<Vec<usize>> {
    let mut steps = Vec::new();
    for owner in owners {
        for &index in kept.steps_by_box.of(owner.id) {
            let index = index as usize;
            if !scene.parts.steps[index].is_group() {
                steps.push(index);
            } else if owner.is_box {
                return None;
            }
        }
    }
    steps.sort_unstable();
    Some(steps)
}
