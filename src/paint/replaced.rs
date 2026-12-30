//! Where the image of an `<img>` goes, as Chromium places, snaps and clips it.

use super::{
    Radii, RoundedRect, Tiling,
    background::{Extent, Placed},
    geometry::{FittedSizes, inset, pixels, snap},
    painted_box::PaintedBox,
};
use crate::{
    Rect,
    css::values::{BoxArea, ObjectFit, Overflow},
    layout::layout_unit,
    style::ComputedStyle,
};

impl PaintedBox {
    /// Places the image of a replaced element in its content box. `None` if
    /// none of it shows. `natural` is the size of the image in its own pixels.
    pub(super) fn place_content(
        &self,
        style: &ComputedStyle,
        natural: (u32, u32),
    ) -> Option<Placed> {
        let natural = [natural.0, natural.1].map(|side| layout_unit(side as f32 * self.scale));
        let content = self.area(self.rect, BoxArea::ContentBox).exact;
        let size = drawn_size(
            style.rare.object_fit,
            [content.width, content.height],
            natural,
        )?;
        let position = &style.rare.object_position;
        let offset = |position, room: f32| layout_unit(pixels(position, room, self.scale));
        let drawn = snap(
            Rect {
                x: content.x + offset(&position.x, content.width - size[0]),
                y: content.y + offset(&position.y, content.height - size[1]),
                width: size[0],
                height: size[1],
            },
            1.0,
        );

        let clips = [style.overflow_x, style.overflow_y].map(|axis| axis != Overflow::Visible);
        let clip = self.content_clip(clips);
        let [mut across, mut down] = Extent::both_of(drawn);
        let [clip_x, clip_y] = Extent::both_of(clip.rect);
        if clips[0] {
            across = across.intersection(clip_x);
        }
        if clips[1] {
            down = down.intersection(clip_y);
        }
        let shown = Extent::rect([across, down]);
        if shown.width <= 0.0 || shown.height <= 0.0 {
            return None;
        }
        Some(Placed {
            // Round corners belong to the whole clip, not to what shows of it.
            rect: if clip.radii.is_zero() {
                shown
            } else {
                clip.rect
            },
            radii: clip.radii,
            tiling: Tiling::once(drawn),
            size: (drawn.width, drawn.height),
        })
    }

    /// What clips the image of a replaced element, whose `overflow` clips the
    /// axes `clips`.
    ///
    /// This is as in Chromium: if both axes clip, it is the content box, and
    /// else the padding box. A content box with round corners is measured from
    /// the snapped border box and may not be on whole pixels.
    fn content_clip(&self, clips: [bool; 2]) -> RoundedRect {
        if clips != [true; 2] {
            return RoundedRect {
                rect: self.clipped_to(BoxArea::PaddingBox).rect,
                radii: Radii::default(),
            };
        }
        let rect = inset(self.bounds, self.insets(BoxArea::ContentBox));
        let radii = self.radii_inside(rect);
        if radii.is_zero() {
            let rect = self.clipped_to(BoxArea::ContentBox).rect;
            return RoundedRect { rect, radii };
        }
        RoundedRect { rect, radii }
    }
}

/// The size that an image of the size `natural` is drawn at in a box of the
/// size `area`, both in pixels. `None` if one of them is empty.
fn drawn_size(fit: ObjectFit, area: [f32; 2], natural: [f32; 2]) -> Option<[f32; 2]> {
    if area.into_iter().chain(natural).any(|side| side <= 0.0) {
        return None;
    }
    let FittedSizes { cover, contain, .. } = FittedSizes::of(area, natural);
    Some(match fit {
        ObjectFit::Fill => area,
        ObjectFit::Contain => contain,
        ObjectFit::Cover => cover,
        ObjectFit::None => natural,
        ObjectFit::ScaleDown if natural[0] > contain[0] || natural[1] > contain[1] => contain,
        ObjectFit::ScaleDown => natural,
    })
}
