//! Paints the parts of a select that are not a plain box: its arrow, and its
//! picker in the default look.
//!
//! Arrows are made of rows of pixels, so that they need no shape of their own.

use super::{Builder, Target, controls::CORNER_RADIUS};
use crate::{
    ControlKind, ElementState, NodeId, Owner, Rect,
    controls::palette,
    css::{PseudoElement, values::Color},
    paint::{Radii, painted_box::PaintedBox},
    style::{ComputedStyle, PICKER_ICON_WIDTH},
};

/// How many strips the arrow of a `::picker-icon` has at most, so that a huge
/// font does not make many items.
const MAX_ICON_STRIPS: f32 = 64.0;

impl Builder<'_> {
    /// Paints `painted` if it is the picker of a select in the default look, or
    /// an option in one. Returns whether it is.
    pub(super) fn picker_part(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        painted: &PaintedBox,
    ) -> bool {
        let Some(select) = self.select_of(target.node) else {
            return false;
        };
        let has_default_look = self
            .scene
            .styles
            .get(select, None)
            .and_then(|style| style.rare.control.as_ref())
            .is_some_and(|look| look.default_look);
        if !has_default_look {
            return false;
        }
        if target.node.pseudo().is_some() {
            let radius = CORNER_RADIUS * self.scale;
            self.frame(
                target,
                painted.bounds,
                radius,
                palette::SURFACE,
                palette::BORDER,
            );
        } else {
            self.option(target, style, painted.bounds);
        }
        true
    }

    /// The select whose picker `node` is, or whose open picker it is an option
    /// in.
    fn select_of(&self, node: Owner) -> Option<NodeId> {
        let dom = self.scene.dom;
        match node.pseudo() {
            Some(PseudoElement::Picker) => Some(node.node()),
            Some(_) => None,
            None if dom.control_kind(node.node()) == Some(ControlKind::Option) => {
                dom.open_select_of(node.node())
            }
            None => None,
        }
    }

    /// Paints an option in the default look. It is lighter while it is
    /// highlighted or under the pointer. The selected one has a mark at its
    /// start.
    fn option(&mut self, target: Target, style: &ComputedStyle, bounds: Rect) {
        let state = self.scene.dom.state(target.node.node());
        let is_lit = state.intersects(ElementState::FOCUS | ElementState::HOVER)
            && !state.contains(ElementState::DISABLED);
        if is_lit {
            self.fill(target, bounds, Radii::default(), palette::SURFACE_HOVER);
        }
        if state.contains(ElementState::CHECKED) {
            let accent = style.accent_color.unwrap_or(palette::ACCENT);
            let mark = Rect {
                width: (3.0 * self.scale).round(),
                ..bounds
            };
            self.fill(target, mark, Radii::default(), accent);
        }
    }

    /// Paints the arrow of a select in the default look: a wedge that points
    /// down, at the end of the content box.
    pub(super) fn select_arrow(&mut self, target: Target, painted: &PaintedBox, color: Color) {
        let bounds = painted.bounds;
        let rows = (3.0 * self.scale).round().max(1.0);
        let width = 2.0 * rows + 1.0;
        let right = bounds.x + bounds.width - painted.borders[1] - (8.0 * self.scale).round();
        let top = bounds.y + ((bounds.height - rows) / 2.0).round();
        for row in 0..rows as u32 {
            let row = row as f32;
            let strip = Rect {
                x: right - width + row,
                y: top + row,
                width: width - 2.0 * row,
                height: 1.0,
            };
            self.fill(target, strip, Radii::default(), color);
        }
    }

    /// Paints the arrow of a select that dropped the default look but keeps
    /// `appearance: auto`: a chevron that points down.
    ///
    /// Recorded from Chromium: its stroke is 1 px, it is 9 px wide and half as
    /// high, and it lies 4 px inside the right border, in the middle.
    pub(super) fn select_chevron(&mut self, target: Target, painted: &PaintedBox, color: Color) {
        let scale = self.scale;
        let bounds = painted.bounds;
        let rows = (4.5 * scale).floor().max(1.0);
        let stroke = (1.5 * scale).round().max(1.0);
        let right = bounds.x + bounds.width - painted.borders[1] - (4.0 * scale).round();
        let left = right - 2.0 * rows;
        let top = bounds.y + ((bounds.height - rows) / 2.0).round();
        for row in 0..rows as u32 {
            let row = row as f32;
            let (left, right) = (left + row, right - row);
            let mut strip = |start: f32, end: f32| {
                let rect = Rect {
                    x: start,
                    y: top + row,
                    width: end - start,
                    height: 1.0,
                };
                self.fill(target, rect, Radii::default(), color);
            };
            // The two arms join near the tip.
            if left + stroke >= right - stroke {
                strip(left, right);
            } else {
                strip(left, left + stroke);
                strip(right - stroke, right);
            }
        }
    }

    /// Paints the arrow in the `::picker-icon` of a select with
    /// `appearance: base-select`: a triangle that points down, at the start of
    /// the content box, in the color of `style`.
    ///
    /// It is as wide as the box that Chromium gives the icon, and goes from
    /// 0.15 em to 0.75 em below the top. That is where Chromium draws a glyph
    /// of a fallback font, which this UI does not have.
    pub(super) fn picker_icon(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        painted: &PaintedBox,
    ) {
        let bounds = painted.bounds;
        let [border_top, border_right, _, border_left] = painted.borders;
        let [padding_top, padding_right, _, padding_left] = painted.paddings;
        let em = style.font_size * self.scale;
        let room = bounds.width - border_left - border_right - padding_left - padding_right;
        let width = room.max(0.0).min(PICKER_ICON_WIDTH * em);
        let left = bounds.x + border_left + padding_left;
        let top = (bounds.y + border_top + padding_top + 0.15 * em).floor();
        let rows = (0.6 * em).round();
        // Each strip has a whole number of rows.
        let step = (rows / MAX_ICON_STRIPS).ceil().max(1.0);
        let mut row = 0.0;
        while row < rows {
            let height = step.min(rows - row);
            // The strip is as wide as the triangle is at the strip's middle.
            let length = width * (1.0 - (row + height / 2.0) / rows);
            let strip = Rect {
                x: left + (width - length) / 2.0,
                y: top + row,
                width: length,
                height,
            };
            self.fill(target, strip, Radii::default(), style.color);
            row += step;
        }
    }
}
