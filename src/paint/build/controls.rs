//! Paints form controls in the default look.
//!
//! Its surfaces are neutral and dark with a thin border. They get lighter under
//! the pointer and darker while pressed. What is checked or filled has the
//! accent color, which is `accent-color` or else a calm blue. So does the ring
//! around a control whose focus shows.

use super::{
    Builder, Target,
    progress::{SWEEP_SHARE, sweep_start},
};
use crate::{
    ControlKind, Rect,
    controls::{ControlLook, palette},
    css::values::Color,
    paint::{
        Item, Radii, bytes,
        geometry::{centered, inset},
        painted_box::PaintedBox,
    },
    style::ComputedStyle,
};

/// The radius of the corners of buttons and fields, in CSS px.
pub(super) const CORNER_RADIUS: f32 = 4.0;

impl Builder<'_> {
    /// Paints the control `painted` of `style`, which `look` describes. A range
    /// has [`default_range`](Self::default_range) instead.
    pub(super) fn default_control(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        look: &ControlLook,
        painted: &PaintedBox,
    ) {
        if self.list.cut {
            return;
        }
        match look.kind {
            ControlKind::Button
            | ControlKind::Text
            | ControlKind::Textarea
            | ControlKind::Password
            | ControlKind::Select => self.field(target, style, look, painted),
            ControlKind::Checkbox => self.checkbox(target, style, look, painted.bounds),
            ControlKind::Radio => self.radio_button(target, style, look, painted.bounds),
            ControlKind::Progress => self.progress_bar(target, style, look, painted.bounds),
            ControlKind::Range | ControlKind::Option | ControlKind::Label => {}
        }
    }

    /// Paints a button, a text field or a closed select.
    fn field(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        look: &ControlLook,
        painted: &PaintedBox,
    ) {
        let radius = CORNER_RADIUS * self.scale;
        self.frame(
            target,
            painted.bounds,
            radius,
            surface(look),
            palette::BORDER,
        );
        if look.kind == ControlKind::Select {
            self.select_arrow(target, painted, palette::text(look.disabled));
        }
        self.focus_ring(target, style, look, painted.bounds, radius);
    }

    fn checkbox(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        look: &ControlLook,
        bounds: Rect,
    ) {
        let scale = self.scale;
        let side = bounds.width.min(bounds.height);
        let rect = centered(bounds, side, side);
        let radius = 3.0 * scale;
        let (fill, edge) = if look.checked || look.indeterminate {
            (accent(style, look), accent(style, look))
        } else {
            (surface(look), palette::BORDER)
        };
        self.frame(target, rect, radius, fill, edge);
        self.focus_ring(target, style, look, rect, radius);

        let mark = if look.disabled {
            palette::TEXT_DISABLED
        } else {
            palette::ON_ACCENT
        };
        if look.indeterminate {
            let dash = centered(rect, (side * 0.6).round(), (2.0 * scale).round().max(1.0));
            self.fill(target, dash, Radii::default(), mark);
        } else if look.checked {
            let size = (side * 0.4).round();
            let square = centered(rect, size, size);
            self.fill(target, square, Radii::uniform(scale), mark);
        }
    }

    fn radio_button(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        look: &ControlLook,
        bounds: Rect,
    ) {
        let accent = accent(style, look);
        let side = bounds.width.min(bounds.height);
        let rect = centered(bounds, side, side);
        let radius = side / 2.0;
        let edge = if look.checked {
            accent
        } else {
            palette::BORDER
        };
        self.frame(target, rect, radius, surface(look), edge);
        self.focus_ring(target, style, look, rect, radius);
        if look.checked {
            let size = (side / 2.0).round();
            let dot = centered(rect, size, size);
            self.fill(target, dot, Radii::uniform(size / 2.0), accent);
        }
    }

    fn progress_bar(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        look: &ControlLook,
        bounds: Rect,
    ) {
        let radius = (bounds.height / 2.0).min(4.0 * self.scale);
        self.frame(target, bounds, radius, palette::SURFACE, palette::BORDER);
        let (start, share) = match look.position {
            Some(position) => (0.0, position),
            None => (sweep_start(self.scene.time), SWEEP_SHARE),
        };
        let filled = Rect {
            x: bounds.x + bounds.width * start,
            width: bounds.width * share,
            ..bounds
        };
        self.fill(target, filled, Radii::uniform(radius), accent(style, look));
    }

    /// Paints the ring that shows the focus around `rect`, whose corners have
    /// the radius `radius`. Does nothing if the focus does not show.
    pub(super) fn focus_ring(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        look: &ControlLook,
        rect: Rect,
        radius: f32,
    ) {
        if !look.focus_visible {
            return;
        }
        let width = (2.0 * self.scale).round().max(1.0);
        self.push(Item::Border {
            node: target.node,
            rect: inset(rect, [-width; 4]),
            radii: Radii::uniform(radius + width),
            widths: [width; 4],
            colors: [bytes(accent(style, look)); 4],
            clip: target.clip,
            transform: self.space,
        });
    }
}

/// The color of the surface of a control.
pub(super) fn surface(look: &ControlLook) -> Color {
    palette::surface(look.hover, look.active, look.disabled)
}

/// The accent color of a control of `style`. While it is disabled, the color is
/// half as opaque.
pub(super) fn accent(style: &ComputedStyle, look: &ControlLook) -> Color {
    let mut accent = style.accent_color.unwrap_or(palette::ACCENT);
    if look.disabled
        && let Color::Rgba { a, .. } = &mut accent
    {
        *a /= 2;
    }
    accent
}
