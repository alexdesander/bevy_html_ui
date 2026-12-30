//! Paints boxes: their shadows, background and border.

use super::{Builder, Target};
use crate::{
    ControlKind, Owner, Rect,
    css::{PseudoElement, values::Display},
    layout::{BoxId, paddings, scrolls},
    paint::{
        Clip, Item, Radii, RoundedRect, bytes,
        geometry::Sides,
        painted_box::{PaintedBox, border_colors},
        shadow::{self, Cast, ShadowBox},
    },
    style::ComputedStyle,
};

impl Builder<'_> {
    /// Paints the box `id` without its content, and its scrollbars.
    pub(super) fn box_step(&mut self, id: BoxId) {
        let Some((node, rect, style)) = self.scene.visible_box(id) else {
            return;
        };
        let target = Target {
            node,
            clip: self.scene.parts.box_clip(id),
        };
        let painted = self.painted_box(id, style, rect);
        if self.picker_part(target, style, &painted) {
            return;
        }
        match (&style.rare.control, node.pseudo()) {
            (Some(look), None) if look.kind == ControlKind::Range => {
                let slider = self.slider(id, node.node(), rect, look);
                if look.default_look {
                    self.default_range(target, style, look, &slider);
                } else {
                    self.decorations(target, style, &painted);
                    self.slider_parts(target, style, look, &slider);
                }
            }
            (Some(look), None) if look.default_look => {
                self.default_control(target, style, look, &painted);
            }
            // Chromium draws its chevron only for a select that keeps
            // `appearance: auto`. One with `base-select` has a
            // `::picker-icon` instead.
            (Some(look), None) if look.kind == ControlKind::Select => {
                self.decorations(target, style, &painted);
                if style.rare.appearance.is_auto() {
                    self.select_chevron(target, &painted, style.color);
                }
            }
            (_, Some(PseudoElement::PickerIcon)) => {
                self.decorations(target, style, &painted);
                self.picker_icon(target, style, &painted);
            }
            _ => self.decorations(target, style, &painted),
        }
        if scrolls(style, self.scene.boxes.get(id).kind) {
            self.box_scrollbars(id, rect);
        }
    }

    /// Paints a part of a control or scrollbar that has a style but no box:
    /// a box of `style` with the border box `rect` in CSS px.
    pub(super) fn styled_part(&mut self, target: Target, style: &ComputedStyle, rect: Rect) {
        if style.display == Display::None || rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let paddings = paddings(style, Some(rect.width));
        let painted = self.new_painted_box(style, rect, paddings);
        self.decorations(target, style, &painted);
    }

    /// The box `id` of `style` with the border box `border_box` in CSS px.
    pub(super) fn painted_box(
        &self,
        id: BoxId,
        style: &ComputedStyle,
        border_box: Rect,
    ) -> PaintedBox {
        let paddings = self.scene.boxes.get(id).layout.padding;
        self.new_painted_box(style, border_box, paddings)
    }

    fn new_painted_box(
        &self,
        style: &ComputedStyle,
        border_box: Rect,
        paddings: taffy::Rect<f32>,
    ) -> PaintedBox {
        PaintedBox::new(
            style,
            border_box,
            self.to_pixels(paddings),
            self.has_border_image(style),
            self.scale,
        )
    }

    /// `sides`, which are in CSS px, in pixels.
    pub(super) fn to_pixels(&self, sides: taffy::Rect<f32>) -> Sides<f32> {
        [sides.top, sides.right, sides.bottom, sides.left].map(|side| side * self.scale)
    }

    /// Paints the shadows, background and border of `painted`, unless the list
    /// is full.
    pub(super) fn decorations(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        painted: &PaintedBox,
    ) {
        if self.list.cut {
            return;
        }
        let has_shadows = !style.rare.box_shadow.is_empty();
        // The background of this element is already on the canvas.
        let is_canvas = self.scene.parts.canvas.map(Owner::from) == Some(target.node);
        if has_shadows {
            self.outer_shadows(target, style, painted, is_canvas);
        }
        if !is_canvas {
            self.background(target, style, painted);
        }
        if has_shadows {
            self.inset_shadows(target, style, painted);
        }
        if painted.has_border_image {
            self.border_image(target, style, painted);
        } else {
            self.border(target, style, painted);
        }
    }

    /// Paints the outer shadows of `painted`. `is_canvas` says whether its
    /// background is on the canvas instead.
    fn outer_shadows(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        painted: &PaintedBox,
        is_canvas: bool,
    ) {
        let shape = painted.shape();
        // As in Chromium, the shadow of an opaque box starts 1 px further
        // inside, so that nothing shows through between the two.
        let is_opaque = !is_canvas && bytes(style.background_color)[3] == 255;
        let cutout = if is_opaque {
            shadow::grown(shape, -1.0)
        } else {
            shape
        };
        // Where a line cuts the box, a clip of its own cuts the shadows.
        let area = shadow::visible_area(style, painted.bounds, painted.edges, self.scale);
        let own_clip = area.map(|rect| {
            Clip {
                rect,
                radii: Radii::default(),
                transform: self.space,
                parent: target.clip,
            }
            .merged(&self.list.clips)
        });
        let target = Target {
            clip: match own_clip {
                Some(_) => Some(self.list.clips.len() as u32),
                None => target.clip,
            },
            ..target
        };
        let shadows = ShadowBox {
            shape,
            edges: painted.edges,
            scale: self.scale,
            to_document: self.shadow_transform(),
        };
        let items = self.list.items.len();
        self.shadows(target, style, &shadows, cutout, false);
        if self.list.items.len() > items {
            self.list.clips.extend(own_clip);
        }
    }

    /// Paints the inset shadows of `painted`, which are inside its padding box.
    fn inset_shadows(&mut self, target: Target, style: &ComputedStyle, painted: &PaintedBox) {
        let shadows = ShadowBox {
            shape: shadow::padding_box(painted.shape(), painted.own_sides(painted.borders)),
            edges: painted.edges,
            scale: self.scale,
            to_document: self.shadow_transform(),
        };
        self.shadows(target, style, &shadows, shadows.shape, true);
    }

    /// Paints the outer or the inset shadows of `style`. `cutout` is cut out of
    /// outer shadows and clips inset ones.
    fn shadows(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        shadows: &ShadowBox,
        cutout: RoundedRect,
        inset: bool,
    ) {
        let RoundedRect { rect, radii } = shadows.cutout(cutout);
        for Cast { shape, blur, color } in shadows.casts(style, inset) {
            self.push(Item::Shadow {
                node: target.node,
                rect,
                radii,
                shape,
                blur,
                color,
                inset,
                clip: target.clip,
                transform: self.space,
            });
        }
    }

    /// Paints the border of `painted`, unless none of its sides shows.
    fn border(&mut self, target: Target, style: &ComputedStyle, painted: &PaintedBox) {
        let rect = painted.bounds;
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let widths = painted.own_sides(painted.borders);
        let colors = border_colors(style);
        let mut sides = widths.iter().zip(&colors);
        if !sides.any(|(width, color)| *width > 0.0 && color[3] > 0) {
            return;
        }
        self.push(Item::Border {
            node: target.node,
            rect,
            radii: painted.radii,
            widths,
            colors,
            clip: target.clip,
            transform: self.space,
        });
    }
}
