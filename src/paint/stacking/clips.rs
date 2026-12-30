//! Clips: what `overflow` cuts off the content of a box.

use crate::{
    Rect,
    css::values::Overflow,
    paint::{
        Radii, RoundedRect,
        clip::Overlap,
        geometry::{ALL_SIDES, intersection, snap},
    },
    style::ComputedStyle,
};

/// How far an axis that does not clip reaches in both directions, in CSS px.
const UNBOUNDED: f32 = (1 << 24) as f32;

/// A clip of a scene: a rounded rectangle, and the clip around it.
///
/// Along an axis that does not clip, the rectangle goes from `-UNBOUNDED` to
/// `UNBOUNDED`.
pub(crate) struct SceneClip {
    /// The rectangle, in CSS px of its space.
    pub(crate) rect: Rect,
    /// Its corners in CSS px.
    pub(in crate::paint) radii: Radii,
    /// The corners of the rectangle after it is snapped to pixels, in pixels.
    pub(in crate::paint) pixel_radii: Radii,
    pub(in crate::paint) space: Option<u32>,
    /// The clip around it, which comes earlier in the list.
    pub(in crate::paint) parent: Option<u32>,
    /// What hit testing clips to instead of `rect`. It differs for some
    /// pickers, see [`picker_hit_area`].
    pub(in crate::paint) hit: Rect,
}

impl SceneClip {
    /// The clip merged with those of `clips` around it, as far as they are in
    /// the same space and the result is one rounded rectangle, both in CSS px
    /// and in pixels.
    pub(super) fn merged(mut self, clips: &[SceneClip], scale: f32) -> SceneClip {
        while let Some(around) = self.parent.and_then(|parent| clips.get(parent as usize))
            && around.space == self.space
            && let Some(overlap) = Overlap::of(self.shape(), around.shape())
            && Overlap::of(self.pixel_shape(scale), around.pixel_shape(scale)) == Some(overlap)
        {
            match overlap {
                Overlap::Inner => {}
                Overlap::Around => {
                    self.rect = around.rect;
                    self.radii = around.radii;
                    self.pixel_radii = around.pixel_radii;
                }
                Overlap::Rect => self.rect = intersection(around.rect, self.rect),
            }
            self.hit = intersection(around.hit, self.hit);
            self.parent = around.parent;
        }
        self
    }

    fn shape(&self) -> RoundedRect {
        RoundedRect {
            rect: self.rect,
            radii: self.radii,
        }
    }

    fn pixel_shape(&self, scale: f32) -> RoundedRect {
        RoundedRect {
            rect: snap(self.rect, scale),
            radii: self.pixel_radii,
        }
    }
}

/// The padding box of a box of `style` with the border box `rect`, on the axes
/// that its `overflow` clips. `None` if it clips none.
pub(super) fn padding_clip(style: &ComputedStyle, rect: Rect) -> Option<Rect> {
    let clips_x = style.overflow_x != Overflow::Visible;
    let clips_y = style.overflow_y != Overflow::Visible;
    if !clips_x && !clips_y {
        return None;
    }
    let (x, width) = if clips_x {
        let x = rect.x + style.border_left_width;
        let right = rect.x + rect.width - style.border_right_width;
        (x, (right - x).max(0.0))
    } else {
        (-UNBOUNDED, 2.0 * UNBOUNDED)
    };
    let (y, height) = if clips_y {
        let y = rect.y + style.border_top_width;
        let bottom = rect.y + rect.height - style.border_bottom_width;
        (y, (bottom - y).max(0.0))
    } else {
        (-UNBOUNDED, 2.0 * UNBOUNDED)
    };
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

/// The corners of the padding box `inner` of a box of `style` with the border
/// box `border_box`, both at `scale`.
///
/// They are the corners of the border box less the borders. As in Chromium,
/// they are then reduced to fit the padding box.
pub(super) fn padding_radii(
    style: &ComputedStyle,
    border_box: Rect,
    inner: Rect,
    scale: f32,
) -> Radii {
    let outer = Radii::of_box(style, border_box, scale, ALL_SIDES);
    if outer.is_zero() {
        return outer;
    }
    let widths = [
        style.border_top_width,
        style.border_right_width,
        style.border_bottom_width,
        style.border_left_width,
    ];
    outer.inset(widths.map(|width| width * scale)).fitted(inner)
}

/// What hit testing clips the content of a picker with square corners to
/// (recorded from Chromium): its border box, less the scrollbars that show.
///
/// `clip` is the area that painting clips to, and `bars` is how much room the
/// scrollbars take.
pub(super) fn picker_hit_area(border_box: Rect, clip: Rect, bars: taffy::Size<f32>) -> Rect {
    let right = if bars.width > 0.0 {
        clip.x + clip.width
    } else {
        border_box.x + border_box.width
    };
    let bottom = if bars.height > 0.0 {
        clip.y + clip.height
    } else {
        border_box.y + border_box.height
    };
    Rect {
        width: right - border_box.x,
        height: bottom - border_box.y,
        ..border_box
    }
}
