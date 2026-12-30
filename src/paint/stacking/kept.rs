//! The view of a kept scene that hit testing and geometry queries walk.

use super::{SceneParts, Space, Step, clips::SceneClip, visible_style};
use crate::{
    Dom, Owner, Rect,
    layout::{BoxId, BoxTree, InlineLayout},
    paint::hit::HitGrid,
    style::{ComputedStyle, Styles},
};

/// Borrowed [`SceneParts`] together with the document they were made from.
///
/// The layout must not have changed since. This is a [`Scene`](super::Scene)
/// that only reads, so it does not have to take the parts out of where they
/// are kept.
pub(crate) struct KeptScene<'a> {
    pub(in crate::paint) dom: &'a Dom,
    boxes: &'a BoxTree,
    pub(in crate::paint) styles: &'a Styles,
    parts: &'a SceneParts,
    /// Finds the steps near a point. Without it, hit testing looks at all
    /// steps.
    pub(crate) grid: Option<&'a HitGrid>,
}

impl<'a> KeptScene<'a> {
    pub(crate) fn new(
        dom: &'a Dom,
        boxes: &'a BoxTree,
        styles: &'a Styles,
        parts: &'a SceneParts,
    ) -> KeptScene<'a> {
        KeptScene {
            dom,
            boxes,
            styles,
            parts,
            grid: None,
        }
    }

    /// The steps in painting order.
    pub(in crate::paint) fn steps(&self) -> &'a [Step] {
        &self.parts.steps
    }

    /// The clips, each after the one around it.
    pub(crate) fn clips(&self) -> &'a [SceneClip] {
        &self.parts.clips
    }

    /// The spaces, each after the one around it.
    pub(crate) fn spaces(&self) -> &'a [Space] {
        &self.parts.spaces
    }

    /// The space of the box `id`, and of its content unless it scrolls.
    pub(crate) fn space(&self, id: BoxId) -> Option<u32> {
        self.parts.place(id).space
    }

    /// The space that `step` paints in.
    pub(crate) fn step_space(&self, step: Step) -> Option<u32> {
        self.parts.step_space(step)
    }

    /// The clip of the background and border of the box `id`.
    pub(in crate::paint) fn box_clip(&self, id: BoxId) -> Option<u32> {
        self.parts.box_clip(id)
    }

    /// The clip of the content of the box `id`.
    pub(crate) fn content_clip(&self, id: BoxId) -> Option<u32> {
        self.parts.content_clip(id)
    }

    /// The point `(x, y)` of the document as layout sees it in the box `id`,
    /// both in CSS px. `None` if the space of the box has no area.
    pub(crate) fn point_in_box(&self, id: BoxId, x: f32, y: f32, scale: f32) -> Option<(f32, f32)> {
        let Some(space) = self.space(id) else {
            return Some((x, y));
        };
        let space = self.parts.spaces.get(space as usize)?;
        let (px, py) = space.absolute?.inverse()?.apply((x * scale, y * scale));
        Some((px / scale - space.shift.0, py / scale - space.shift.1))
    }

    /// Whether the point `(x, y)` of the document, in CSS px, is on the
    /// scrollbars of the viewport.
    pub(in crate::paint) fn on_viewport_bars(&self, x: f32, y: f32) -> bool {
        self.parts
            .viewport_bars
            .as_ref()
            .is_some_and(|viewport| viewport.bars.bars.hit(x, y, (0.0, 0.0)).is_some())
    }

    /// The border box of the box `id` in CSS px of its space.
    pub(crate) fn rect(&self, id: BoxId) -> Option<Rect> {
        self.parts.rect(self.boxes, id)
    }

    /// The element of the box `id`, if it has one.
    pub(in crate::paint) fn node(&self, id: BoxId) -> Option<Owner> {
        self.boxes.boxes.get(id.index())?.node
    }

    /// The style of `node`, if it is visible.
    pub(in crate::paint) fn visible_style(&self, node: Owner) -> Option<&'a ComputedStyle> {
        visible_style(self.styles, node)
    }

    /// The inline layout of the inline root `root` and its border box in CSS
    /// px of its space.
    pub(crate) fn inline(&self, root: BoxId) -> Option<(&'a InlineLayout, Rect)> {
        Some((self.boxes.inline(root)?, self.rect(root)?))
    }
}
