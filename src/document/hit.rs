//! What is under a point: elements, scrollbars, sliders and the cursor.
//!
//! Hit tests walk the scene that the display list was painted from, so they
//! follow the same order, clips and transforms. After an update they build
//! nothing.

use super::Document;
use crate::{
    Axis, ControlKind, NodeId, Owner, ScrollbarHit,
    css::{Cursor, PseudoElement},
    layout::{self, Slider, Thumb},
    paint,
};

impl Document {
    /// The elements under the point `(x, y)`, topmost first, as of the last
    /// [`update_layout`](Self::update_layout). The point is in CSS px from the
    /// document's origin.
    ///
    /// As `elementsFromPoint` does, this finds
    ///
    /// - each element whose border box holds the point, without its rounded
    ///   corners and within its clips,
    /// - each inline element and the element of each text with a line box
    ///   there,
    /// - the root element, always last.
    ///
    /// Elements that paint nothing are found too. Elements whose `visibility`
    /// is not `visible` or whose `pointer-events` is `none` are not, but the
    /// root element is found whatever its `pointer-events`. Nothing is under a
    /// point on the viewport's scrollbars, or in a transformed element without
    /// an area.
    ///
    /// A pseudo-element counts as its element. The element may come a second
    /// time for its own box.
    pub fn elements_at(&self, x: f32, y: f32) -> Vec<NodeId> {
        self.with_scene(|scene, scale| paint::elements_at(scene, x, y, scale))
    }

    /// The topmost element under the point `(x, y)`, in CSS px from the
    /// document's origin. `None` for a document without a root element.
    ///
    /// This is the first of [`elements_at`](Self::elements_at), and so the root
    /// element where nothing else is hit. There is one difference: over the
    /// viewport's scrollbars this is the root element too. In Chromium, pointer
    /// events have it as their target there, but `elementsFromPoint` finds
    /// nothing.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<NodeId> {
        self.owner_at(x, y).map(Owner::node)
    }

    /// The element of [`hit_test`](Self::hit_test), or its pseudo-element if
    /// that is hit.
    fn owner_at(&self, x: f32, y: f32) -> Option<Owner> {
        self.with_scene(|scene, scale| paint::element_at(scene, x, y, scale))
    }

    /// The computed `cursor` of what [`hit_test`](Self::hit_test) finds at
    /// `(x, y)`, or of its pseudo-element if that is hit.
    ///
    /// `default` stands for `auto`, and for a point where nothing is hit.
    pub fn cursor_at(&self, x: f32, y: f32) -> Cursor {
        let cursor = self
            .owner_at(x, y)
            .and_then(|owner| self.styles.of(owner))
            .map_or(Cursor::Default, |style| style.cursor);
        if cursor == Cursor::Auto {
            Cursor::Default
        } else {
            cursor
        }
    }

    /// The scroll container whose scrollbar is under the point `(x, y)`, in
    /// CSS px from the document's origin, and the part of the scrollbar.
    ///
    /// [`hit_test`](Self::hit_test) finds the container itself over its
    /// scrollbars, so an element above them hides them. The scrollbars of the
    /// viewport are above everything, and come with
    /// [`scroller`](Self::scroller).
    pub fn scrollbar_at(&self, x: f32, y: f32) -> Option<(NodeId, ScrollbarHit)> {
        if let Some(html) = self.scroller()
            && let Some(bars) = layout::viewport_bars(&self.boxes, &self.dom, &self.styles)
        {
            let offset = self.scroll_offset(html).unwrap_or_default();
            if let Some(hit) = bars.hit(x, y, offset) {
                return Some((html, hit));
            }
        }
        let node = self.hit_test(x, y)?;
        let bars = layout::bars(&self.boxes, &self.styles, node)?;
        let (x, y) = self.point_in_box_of(node, x, y)?;
        let offset = self.scroll_offset(node).unwrap_or_default();
        Some((node, bars.hit(x, y, offset)?))
    }

    /// The thumb of the scrollbar along `axis` of the scroll container `node`,
    /// or of the viewport for [`scroller`](Self::scroller). `None` if no thumb
    /// shows.
    ///
    /// The point `(x, y)`, in CSS px from the document's origin, comes back in
    /// the coordinates of the thumb.
    pub(crate) fn thumb_at(
        &self,
        node: NodeId,
        axis: Axis,
        x: f32,
        y: f32,
    ) -> Option<(Thumb, (f32, f32))> {
        if self.scroller() == Some(node) {
            let bars = layout::viewport_bars(&self.boxes, &self.dom, &self.styles)?;
            return Some((bars.bars[axis.index()]?.thumb?, (x, y)));
        }
        let thumb = layout::bars(&self.boxes, &self.styles, node)?.bars[axis.index()]?.thumb?;
        Some((thumb, self.point_in_box_of(node, x, y)?))
    }

    /// The parts of the range `node` at its current value, as of the last
    /// layout. `None` if it is no range.
    ///
    /// The point `(x, y)`, in CSS px from the document's origin, comes back in
    /// the coordinates of the parts.
    pub(crate) fn slider_at(&self, node: NodeId, x: f32, y: f32) -> Option<(Slider, (f32, f32))> {
        let style = self.styles.get(node, None)?;
        if style.rare.control.as_ref()?.kind != ControlKind::Range {
            return None;
        }
        let layout_box = self.boxes.get(self.boxes.box_of(node)?);
        let part = |pseudo| self.styles.get(node, Some(pseudo));
        let slider = Slider::in_box(
            layout_box.rect?,
            &layout_box.layout,
            part(PseudoElement::SliderTrack),
            part(PseudoElement::SliderThumb),
            self.dom.range_position(node)?,
        );
        Some((slider, self.point_in_box_of(node, x, y)?))
    }

    /// The point `(x, y)`, in CSS px from the document's origin, in the
    /// coordinates that layout placed the box of `node` in.
    fn point_in_box_of(&self, node: NodeId, x: f32, y: f32) -> Option<(f32, f32)> {
        let id = self.boxes.box_of(node)?;
        self.with_scene(|scene, scale| scene.point_in_box(id, x, y, scale))
    }

    /// [`elements_at`](Self::elements_at) found in a scene that is built whole,
    /// step by step.
    #[cfg(test)]
    pub(crate) fn whole_elements_at(&self, x: f32, y: f32) -> Vec<NodeId> {
        let (dom, boxes, styles) = (&self.dom, &self.boxes, &self.styles);
        let scale = self.viewport.scale;
        let parts = paint::Scene::new(dom, boxes, styles, scale).into_parts();
        let scene = paint::KeptScene::new(dom, boxes, styles, &parts);
        paint::elements_at(&scene, x, y, scale)
    }
}
