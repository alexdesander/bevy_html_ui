//! Paints the track and the thumb of a range.

use super::{
    Builder, Target,
    controls::{accent, surface},
};
use crate::{
    NodeId, Owner, Rect,
    controls::{ControlLook, palette},
    css::{PseudoElement, values::Display},
    layout::{BoxId, Slider},
    paint::{
        Radii,
        geometry::{centered, snap},
    },
    style::ComputedStyle,
};

impl Builder<'_> {
    /// Where the track and the thumb of the range `node` are, at the value that
    /// `look` shows. It is laid out as the box `id` with the border box `rect`,
    /// in CSS px of its space.
    pub(super) fn slider(&self, id: BoxId, node: NodeId, rect: Rect, look: &ControlLook) -> Slider {
        let styles = self.scene.styles;
        Slider::in_box(
            rect,
            &self.scene.boxes.get(id).layout,
            styles.get(node, Some(PseudoElement::SliderTrack)),
            styles.get(node, Some(PseudoElement::SliderThumb)),
            look.position.unwrap_or(0.0),
        )
    }

    /// Paints a range in the default look: a bar along the track that is filled
    /// up to the thumb, and a round knob in the thumb.
    pub(super) fn default_range(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        look: &ControlLook,
        slider: &Slider,
    ) {
        if self.list.cut {
            return;
        }
        let accent = accent(style, look);
        let track = snap(slider.track, self.scale);
        let thumb = snap(slider.thumb, self.scale);
        let height = (4.0 * self.scale).round();
        let bar = Rect {
            x: track.x + (thumb.width / 2.0).round(),
            y: track.y + ((track.height - height) / 2.0).round(),
            width: (track.width - thumb.width).max(0.0),
            height,
        };
        let filled = Rect {
            width: (thumb.x - track.x).clamp(0.0, bar.width),
            ..bar
        };
        let round_ends = Radii::uniform(height / 2.0);
        self.fill(target, bar, round_ends, surface(look));
        self.fill(target, filled, round_ends, accent);

        let knob = knob(thumb);
        let radius = knob.width / 2.0;
        self.frame(target, knob, radius, palette::text(look.disabled), accent);
        self.focus_ring(target, style, look, knob, radius);
    }

    /// Paints the track and the thumb of a range that has dropped the default
    /// look, as the styles of the two say. A thumb that keeps its `appearance`
    /// has the knob of the default look.
    ///
    /// The thumb is inside the track, so it is not displayed if the track is
    /// not. Recorded from Chromium.
    pub(super) fn slider_parts(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        look: &ControlLook,
        slider: &Slider,
    ) {
        let range = target.node.node();
        let styles = self.scene.styles;
        let part = |pseudo| Target {
            node: Owner::pseudo_of(range, pseudo),
            clip: target.clip,
        };
        if let Some(track) = styles.get(range, Some(PseudoElement::SliderTrack)) {
            if track.display == Display::None {
                return;
            }
            self.styled_part(part(PseudoElement::SliderTrack), track, slider.track);
        }
        let Some(thumb) = styles.get(range, Some(PseudoElement::SliderThumb)) else {
            return;
        };
        let target = part(PseudoElement::SliderThumb);
        self.styled_part(target, thumb, slider.thumb);
        if thumb.rare.appearance.is_auto() && thumb.display != Display::None && !self.list.cut {
            let knob = knob(snap(slider.thumb, self.scale));
            let fill = palette::text(look.disabled);
            self.frame(target, knob, knob.width / 2.0, fill, accent(style, look));
        }
    }
}

/// The square of the round knob in `thumb`.
fn knob(thumb: Rect) -> Rect {
    let side = (thumb.width.min(thumb.height) * 0.75).round();
    centered(thumb, side, side)
}
