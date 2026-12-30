//! A box as its background, border and shadows see it, in pixels.

use super::{
    Radii, RoundedRect,
    geometry::{ALL_SIDES, Sides, inset, round, scaled, snap},
};
use crate::{Rect, css::values::BoxArea, style::ComputedStyle};

/// Something with a background: a box, the part of an inline element on one
/// line, or the canvas.
///
/// The parts of an inline element share one background. It is placed as if all
/// of them stood side by side in one row, so there are two rectangles: `whole`
/// is that row, and `rect` is the part on this line.
pub(super) struct PaintedBox {
    pub(super) kind: PaintedKind,
    /// The border box in CSS px. For the part of an inline element it is the
    /// row of all parts, at the place where this part is on its line.
    pub(super) whole: Rect,
    /// What of it paints here, in CSS px.
    pub(super) rect: Rect,
    /// `rect` snapped to pixels.
    pub(super) bounds: Rect,
    /// The corners of `bounds`.
    pub(super) radii: Radii,
    /// Which sides of `bounds` are sides of the box. The others are where a
    /// line cuts it.
    pub(super) edges: Sides<bool>,
    /// The border box in CSS px that backgrounds are placed in. This is
    /// `whole`, but for the canvas it is the box of the root element.
    pub(super) origin: Rect,
    /// The border widths of `origin`, in whole pixels.
    pub(super) borders: Sides<f32>,
    /// The paddings of `origin`, in pixels.
    pub(super) paddings: Sides<f32>,
    /// Whether a border image paints instead of its border.
    pub(super) has_border_image: bool,
    pub(super) scale: f32,
}

/// What a [`PaintedBox`] is.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum PaintedKind {
    /// A whole box. Only for these does Chromium start the areas inside the
    /// border at whole pixels.
    Box,
    /// The part of an inline element on one line.
    Line,
    /// The canvas, which no `background-clip` clips.
    Canvas,
}

/// An area of a box, such as its padding box, in pixels.
pub(super) struct Area {
    pub(super) exact: Rect,
    pub(super) snapped: Rect,
    /// The left and top edge, each snapped where it meets the border, and
    /// exact elsewhere.
    pub(super) start: [f32; 2],
}

impl PaintedBox {
    /// A whole box of `style` with the border box `border_box`, in CSS px, and
    /// `paddings` in pixels.
    pub(super) fn new(
        style: &ComputedStyle,
        border_box: Rect,
        paddings: Sides<f32>,
        has_border_image: bool,
        scale: f32,
    ) -> PaintedBox {
        let bounds = snap(border_box, scale);
        PaintedBox {
            kind: PaintedKind::Box,
            whole: border_box,
            rect: border_box,
            bounds,
            radii: Radii::of_box(style, bounds, scale, ALL_SIDES),
            edges: ALL_SIDES,
            origin: border_box,
            borders: border_widths(style, scale),
            paddings,
            has_border_image,
            scale,
        }
    }

    /// `bounds` with its corners.
    pub(super) fn shape(&self) -> RoundedRect {
        RoundedRect {
            rect: self.bounds,
            radii: self.radii,
        }
    }

    /// `widths`, but 0 on the sides where a line cuts the box.
    pub(super) fn own_sides(&self, mut widths: Sides<f32>) -> Sides<f32> {
        for (width, edge) in widths.iter_mut().zip(self.edges) {
            if !edge {
                *width = 0.0;
            }
        }
        widths
    }

    /// How far `area` lies inside the border box on each side, in pixels.
    pub(super) fn insets(&self, area: BoxArea) -> Sides<f32> {
        match area {
            BoxArea::BorderBox => [0.0; 4],
            BoxArea::PaddingBox => self.borders,
            BoxArea::ContentBox => {
                let mut insets = self.borders;
                for (inset, padding) in insets.iter_mut().zip(self.paddings) {
                    *inset += padding;
                }
                insets
            }
        }
    }

    /// The area `area` of the border box `rect`, which is in CSS px.
    pub(super) fn area(&self, rect: Rect, area: BoxArea) -> Area {
        let meets_border = match area {
            BoxArea::BorderBox => false,
            BoxArea::PaddingBox => true,
            BoxArea::ContentBox => self.paddings == [0.0; 4],
        };
        self.inner_area(rect, self.insets(area), [meets_border; 4])
    }

    /// The area that lies `insets` inside the border box `rect`, which is in
    /// CSS px. `meets_border` says on which sides it ends at the border.
    fn inner_area(&self, rect: Rect, insets: Sides<f32>, meets_border: Sides<bool>) -> Area {
        let exact = inset(scaled(rect, self.scale), insets);
        let snapped = snap(exact, 1.0);
        let start = |meets_border: bool, exact: f32, snapped: f32| {
            if meets_border && self.kind == PaintedKind::Box {
                snapped
            } else {
                exact
            }
        };
        let [top, _, _, left] = meets_border;
        Area {
            exact,
            snapped,
            start: [
                start(left, exact.x, snapped.x),
                start(top, exact.y, snapped.y),
            ],
        }
    }

    /// What a background layer with the `background-clip` `clip` paints of the
    /// whole box.
    ///
    /// As in Chromium, the sides of the border with an opaque color are left
    /// out of the border box, even if they have no width, unless a border image
    /// is in their place.
    pub(super) fn background_area(&self, style: &ComputedStyle, clip: BoxArea) -> Area {
        if self.kind == PaintedKind::Canvas {
            return Area {
                exact: self.bounds,
                snapped: self.bounds,
                start: [self.bounds.x, self.bounds.y],
            };
        }
        if clip != BoxArea::BorderBox || self.kind != PaintedKind::Box || self.has_border_image {
            return self.area(self.whole, clip);
        }
        let is_opaque = border_colors(style).map(|color| color[3] == 255);
        let mut insets = self.borders;
        for (inset, is_opaque) in insets.iter_mut().zip(is_opaque) {
            if !is_opaque {
                *inset = 0.0;
            }
        }
        self.inner_area(self.whole, insets, is_opaque)
    }

    /// The part of `bounds` that the `background-clip` `area` leaves.
    pub(super) fn clipped_to(&self, area: BoxArea) -> RoundedRect {
        if self.kind == PaintedKind::Canvas {
            return self.shape();
        }
        let insets = self.own_sides(self.insets(area));
        let rect = snap(inset(scaled(self.rect, self.scale), insets), 1.0);
        RoundedRect {
            rect,
            radii: self.radii_inside(rect),
        }
    }

    /// The corners of `rect`, which lies inside `bounds`.
    pub(super) fn radii_inside(&self, rect: Rect) -> Radii {
        let bounds = self.bounds;
        self.radii.inset([
            rect.y - bounds.y,
            bounds.x + bounds.width - (rect.x + rect.width),
            bounds.y + bounds.height - (rect.y + rect.height),
            rect.x - bounds.x,
        ])
    }
}

/// The border widths of `style`, in whole pixels.
pub(super) fn border_widths(style: &ComputedStyle, scale: f32) -> Sides<f32> {
    [
        style.border_top_width,
        style.border_right_width,
        style.border_bottom_width,
        style.border_left_width,
    ]
    .map(|width| round(width * scale).max(0.0))
}

/// The border colors of `style`.
pub(super) fn border_colors(style: &ComputedStyle) -> Sides<[u8; 4]> {
    [
        style.border_top_color,
        style.border_right_color,
        style.border_bottom_color,
        style.border_left_color,
    ]
    .map(super::bytes)
}
