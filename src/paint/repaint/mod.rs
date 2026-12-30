//! Updates a display list by painting only the steps of what changed again.
//!
//! [`repaint`] first finds and paints these steps, which can fail without a
//! change to the items of the list. Then it puts the new items in place of the
//! old ones.
//!
//! | File | What it does |
//! | --- | --- |
//! | `steps` | paints the steps of changed boxes and text again |
//! | `top_layer` | paints the whole top layer again |
//! | `splices` | puts the new items into the list |

mod splices;
mod steps;
mod top_layer;

use std::{sync::OnceLock, time::Duration};

use super::{DisplayList, kept::Kept, stacking::Scene};
use crate::{
    Dom,
    image::Images,
    layout::{BoxTree, LayoutChanges, bars, viewport_bars},
    style::Styles,
};
use steps::RepaintedStep;
use top_layer::TopLayerPaint;

/// Paints what `changed` in the layout into `list` again. [`build`] made `list`
/// and `kept` from the same box tree.
///
/// - The boxes in `changed` moved, or their layout or style changed, but not in
///   a way that changes the painting order, clips, spaces or groups.
/// - The inline roots in `changed` have other content, lines or styles.
/// - If the top layer changed, its boxes are new. Its steps, spaces and clips
///   are then found again, and all its items are painted again.
/// - Nothing else changed.
///
/// Returns whether the content of the list changed. [`DisplayList::change`] then
/// says how, relative to the revision of the list.
///
/// Returns `None` if a new build is needed. The items of `list` are then as
/// before, but `kept` may no longer describe them. The reasons are:
///
/// - The list is full.
/// - A changed box makes a clip or a group, or is transformed.
/// - A changed box paints the canvas, or it is the box of the root element and
///   the canvas has images, which are placed in it.
/// - A changed inline root has a part of an inline element that a block splits.
/// - A step adds a clip, or added one before.
/// - A step in a group paints another number of items. The number decides
///   whether the group is a picture.
/// - Scrollbars changed.
/// - The top layer changed and has or had a group.
///
/// [`build`]: super::build()
#[allow(clippy::too_many_arguments)]
pub(crate) fn repaint(
    list: &mut DisplayList,
    kept: &mut Kept,
    dom: &Dom,
    boxes: &BoxTree,
    styles: &Styles,
    images: &Images,
    scale: f32,
    changed: &LayoutChanges,
    time: Duration,
) -> Option<bool> {
    let has_same_boxes = kept.digests.len() == boxes.boxes.len();
    if list.cut || changed.all || !(changed.top_layer || has_same_boxes) {
        return None;
    }
    // Boxes can have moved.
    kept.grid = OnceLock::new();
    let mut scene = kept.take_scene(dom, boxes, styles);
    scene.time = time;
    let repainted = paint_changes(list, kept, &mut scene, images, scale, changed);
    kept.scene = scene.into_parts();
    Some(splices::put_in_place(list, kept, repainted?, scale))
}

/// What was painted again.
struct Repainted {
    /// The steps before the top layer, by their index.
    steps: Vec<RepaintedStep>,
    /// The top layer, if it changed.
    top: Option<TopLayerPaint>,
    totals: Totals,
}

/// What [`Kept`] holds about the whole list.
struct Totals {
    /// By box, the digest of the text of an inline root.
    digests: Vec<Option<u64>>,
    /// How much all items count toward the limit.
    weight: usize,
}

/// Paints what `changed` again, without a change to the items of `list`. `None`
/// if a new build is needed.
fn paint_changes(
    list: &mut DisplayList,
    kept: &mut Kept,
    scene: &mut Scene,
    images: &Images,
    scale: f32,
    changed: &LayoutChanges,
) -> Option<Repainted> {
    if !changed.top_layer {
        if !has_same_scrollbars(scene) {
            return None;
        }
        let (steps, totals) = steps::repaint(list, kept, scene, images, scale, changed)?;
        return Some(Repainted {
            steps,
            top: None,
            totals,
        });
    }
    let old = top_layer::replace_steps(list, kept, scene, scale)?;
    if !has_same_scrollbars(scene) {
        return None;
    }
    let changed = old.changes_outside(changed, scene);
    let (steps, mut totals) = steps::repaint(list, kept, scene, images, scale, &changed)?;
    totals.weight -= old.weight;
    let (top, totals) = top_layer::paint(list, scene, images, scale, totals)?;
    Some(Repainted {
        steps,
        top: Some(top),
        totals,
    })
}

/// Whether all scrollbars are still where they were painted, in the same
/// styles. They also depend on the layout of what their container holds, so
/// they can change without a change to the container.
fn has_same_scrollbars(scene: &Scene) -> bool {
    let Scene {
        dom, boxes, styles, ..
    } = *scene;
    let mut containers = scene.parts.scrollbars.iter();
    if !containers.all(|(_, old)| bars(boxes, styles, old.node) == Some(old.bars)) {
        return false;
    }
    let old = scene.parts.viewport_bars.as_ref();
    let viewport = viewport_bars(boxes, dom, styles);
    if viewport != old.map(|old| old.bars.bars) {
        return false;
    }
    let new_styles = dom.document_element().and_then(|html| styles.bars(html));
    viewport.is_none() || new_styles == old.and_then(|old| old.styles.as_deref())
}
