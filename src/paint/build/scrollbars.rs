//! Paints scrollbars, either as `::-webkit-scrollbar` rules style them or in
//! the default look: a light track with a round gray thumb.

use super::{Builder, Target};
use crate::{
    Owner, Rect,
    css::{PseudoElement, values::Color},
    layout::{Axis, BoxId},
    paint::{
        Radii,
        geometry::{moved, snap},
        stacking::SceneBars,
    },
};

/// The color of the track and the corner in the default look.
const TRACK: Color = Color::Rgba {
    r: 241,
    g: 241,
    b: 241,
    a: 255,
};

/// The color of the thumb in the default look.
const THUMB: Color = Color::Rgba {
    r: 168,
    g: 168,
    b: 168,
    a: 255,
};

impl Builder<'_> {
    /// Paints the scrollbars of the box `id`, if it has any. Its border box is
    /// `rect`, in CSS px of its space.
    pub(super) fn box_scrollbars(&mut self, id: BoxId, rect: Rect) {
        let scrollbars = &self.scene.parts.scrollbars;
        let Ok(found) = scrollbars.binary_search_by_key(&id.index(), |(owner, _)| owner.index())
        else {
            return;
        };
        let Some(laid_out) = self.scene.boxes.get(id).rect else {
            return;
        };
        let by = (rect.x - laid_out.x, rect.y - laid_out.y);
        let clip = self.scene.parts.box_clip(id);
        self.scrollbars(&scrollbars[found].1, by, clip);
    }

    /// Paints `scrollbars`, moved by `by` in CSS px from where layout placed
    /// them. Each thumb is in a space of its own, which the scroll offset
    /// moves.
    pub(super) fn scrollbars(&mut self, scrollbars: &SceneBars, by: (f32, f32), clip: Option<u32>) {
        let styles = self.scene.styles.bars(scrollbars.node);
        let part = |pseudo| Target {
            node: Owner::pseudo_of(scrollbars.node, pseudo),
            clip,
        };
        let track_part = part(PseudoElement::ScrollbarTrack);
        let thumb_part = part(PseudoElement::ScrollbarThumb);
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let Some(bar) = scrollbars.bars.bars[axis.index()] else {
                continue;
            };
            let track = moved(bar.track, by);
            let styles = styles.map(|styles| &styles.axes[axis.index()]);
            match styles {
                Some([bar_style, track_style, _]) => {
                    self.styled_part(part(PseudoElement::Scrollbar), bar_style, track);
                    self.styled_part(track_part, track_style, track);
                }
                None => self.track(track_part, track),
            }
            let Some(thumb) = bar.thumb_rect(axis, 0.0) else {
                continue;
            };
            let thumb = moved(thumb, by);
            let around = self.space;
            self.space = scrollbars.thumbs[axis.index()];
            match styles {
                Some([_, _, thumb_style]) => self.styled_part(thumb_part, thumb_style, thumb),
                None => self.thumb(thumb_part, axis, track, thumb),
            }
            self.space = around;
        }
        if let Some(corner) = scrollbars.bars.corner {
            let corner = moved(corner, by);
            let target = part(PseudoElement::ScrollbarCorner);
            match styles {
                Some(styles) => self.styled_part(target, &styles.corner, corner),
                None => self.track(target, corner),
            }
        }
    }

    /// Paints a track or a corner in the default look.
    fn track(&mut self, target: Target, track: Rect) {
        let rect = snap(track, self.scale);
        self.fill(target, rect, Radii::default(), TRACK);
    }

    /// Paints a thumb in the default look: with round ends, and narrower than
    /// its track by a fifth of the track's thickness on each side.
    fn thumb(&mut self, target: Target, axis: Axis, track: Rect, thumb: Rect) {
        let gap = (track.width.min(track.height) / 5.0).floor();
        let (x, y) = match axis {
            Axis::Horizontal => (1.0, gap),
            Axis::Vertical => (gap, 1.0),
        };
        let thumb = Rect {
            x: thumb.x + x,
            y: thumb.y + y,
            width: (thumb.width - 2.0 * x).max(0.0),
            height: (thumb.height - 2.0 * y).max(0.0),
        };
        let bounds = snap(thumb, self.scale);
        let radius = bounds.width.min(bounds.height) / 2.0;
        self.fill(target, bounds, Radii::uniform(radius), THUMB);
    }
}
