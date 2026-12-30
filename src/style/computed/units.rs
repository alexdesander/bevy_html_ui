//! Lengths and percentages to px.

use std::sync::Arc;

use crate::{
    css::values::{
        CalcNode, CornerRadius, Gap, Image, Length, LengthPercentage, LengthPercentageAuto,
        LengthPercentageNone, Position2, Shadow,
    },
    limits::MAX_LENGTH,
};

/// The font size of `medium`, in px.
pub(in crate::style) const MEDIUM_FONT_SIZE: f32 = 16.0;

/// What relative lengths resolve against.
#[derive(Clone, Copy, Debug)]
pub(in crate::style) struct Units {
    /// The font size of the element, in px. For `font-size` itself, that of
    /// its parent.
    pub(in crate::style) em: f32,
    /// The font size of the root element, in px.
    pub(in crate::style) rem: f32,
    /// In px.
    pub(in crate::style) viewport_width: f32,
    /// In px.
    pub(in crate::style) viewport_height: f32,
    /// Physical pixels per px.
    pub(in crate::style) scale: f32,
}

impl Units {
    /// The units for values that are already computed, and so hold no
    /// relative length.
    pub(in crate::style) fn of_computed_values(scale: f32) -> Units {
        Units {
            em: 0.0,
            rem: 0.0,
            viewport_width: 0.0,
            viewport_height: 0.0,
            scale,
        }
    }

    fn px(&self, length: Length) -> f32 {
        let (value, unit) = match length {
            Length::Px(value) => (value, 1.0),
            Length::Em(value) => (value, self.em),
            Length::Rem(value) => (value, self.rem),
            Length::Vw(value) => (value, self.viewport_width / 100.0),
            Length::Vh(value) => (value, self.viewport_height / 100.0),
            Length::Vmin(value) => (value, self.viewport_width.min(self.viewport_height) / 100.0),
            Length::Vmax(value) => (value, self.viewport_width.max(self.viewport_height) / 100.0),
        };
        clamp_length(f64::from(value) * f64::from(unit))
    }

    /// The sum of the lengths of a `calc()`, in px.
    fn calc_px(&self, calc: &CalcNode) -> f32 {
        let terms = [
            (calc.px, 1.0),
            (calc.em, self.em),
            (calc.rem, self.rem),
            (calc.vw, self.viewport_width / 100.0),
            (calc.vh, self.viewport_height / 100.0),
            (
                calc.vmin,
                self.viewport_width.min(self.viewport_height) / 100.0,
            ),
            (
                calc.vmax,
                self.viewport_width.max(self.viewport_height) / 100.0,
            ),
        ];
        clamp_length(
            terms
                .iter()
                .map(|&(value, unit)| f64::from(value) * f64::from(unit))
                .sum(),
        )
    }

    /// A length or percentage with its lengths in px.
    ///
    /// A `calc()` without a percentage becomes a plain length. For a
    /// `non_negative` property, lengths below 0 become 0.
    pub(super) fn length_percentage(
        &self,
        value: &LengthPercentage,
        non_negative: bool,
    ) -> LengthPercentage {
        let floor = |px: f32| if non_negative { px.max(0.0) } else { px };
        match value {
            LengthPercentage::Length(length) => px(floor(self.px(*length))),
            LengthPercentage::Percentage(fraction) => LengthPercentage::Percentage(*fraction),
            LengthPercentage::Calc(calc) => {
                let total = self.calc_px(calc);
                if calc.percentage == 0.0 {
                    return px(floor(total));
                }
                if total == 0.0 {
                    return LengthPercentage::Percentage(calc.percentage);
                }
                let computed = CalcNode {
                    percentage: calc.percentage,
                    px: total,
                    ..CalcNode::default()
                };
                // Share the declared node where it is computed already.
                if **calc == computed {
                    LengthPercentage::Calc(calc.clone())
                } else {
                    LengthPercentage::Calc(Arc::new(computed))
                }
            }
        }
    }

    /// [`length_percentage`](Self::length_percentage) for a value that may
    /// be `auto`.
    pub(super) fn auto(
        &self,
        value: &LengthPercentageAuto,
        non_negative: bool,
    ) -> LengthPercentageAuto {
        match value {
            LengthPercentageAuto::Auto => LengthPercentageAuto::Auto,
            LengthPercentageAuto::LengthPercentage(value) => {
                LengthPercentageAuto::LengthPercentage(self.length_percentage(value, non_negative))
            }
        }
    }

    /// A `max-width` or `max-height` with its lengths in px.
    pub(super) fn maximum(&self, value: &LengthPercentageNone) -> LengthPercentageNone {
        match value {
            LengthPercentageNone::None => LengthPercentageNone::None,
            LengthPercentageNone::LengthPercentage(value) => {
                LengthPercentageNone::LengthPercentage(self.length_percentage(value, true))
            }
        }
    }

    /// A gap with its lengths in px.
    pub(super) fn gap(&self, value: &Gap) -> Gap {
        match value {
            Gap::Normal => Gap::Normal,
            Gap::LengthPercentage(value) => {
                Gap::LengthPercentage(self.length_percentage(value, true))
            }
        }
    }

    /// The radii of a corner with their lengths in px.
    pub(super) fn corner(&self, value: &CornerRadius) -> CornerRadius {
        CornerRadius {
            horizontal: self.length_percentage(&value.horizontal, true),
            vertical: self.length_percentage(&value.vertical, true),
        }
    }

    /// A position with its lengths in px.
    pub(super) fn position(&self, position: &Position2) -> Position2 {
        Position2 {
            x: self.length_percentage(&position.x, false),
            y: self.length_percentage(&position.y, false),
        }
    }

    /// An image with its lengths in px. `currentcolor` stays.
    pub(super) fn image(&self, image: &Image) -> Image {
        image.map(
            |value, non_negative| self.length_percentage(value, non_negative),
            |color| color,
        )
    }

    /// A shadow with its lengths in px. `currentcolor` stays.
    pub(super) fn shadow(&self, shadow: &Shadow) -> Shadow {
        Shadow {
            x: self.length_percentage(&shadow.x, false),
            y: self.length_percentage(&shadow.y, false),
            blur: self.length_percentage(&shadow.blur, true),
            spread: self.length_percentage(&shadow.spread, false),
            color: shadow.color,
            inset: shadow.inset,
        }
    }

    /// A border width in px, "snapped as a border width" as CSS Values says:
    /// rounded down to whole physical pixels, but to at least one if it is
    /// not zero.
    pub(super) fn border_width(&self, value: &LengthPercentage) -> f32 {
        let width = self.absolute(value, 0.0).max(0.0);
        let scale = if self.scale > 0.0 && self.scale.is_finite() {
            self.scale
        } else {
            1.0
        };
        let pixels = width * scale;
        let snapped = if pixels > 0.0 && pixels < 1.0 {
            1.0
        } else {
            pixels.floor()
        };
        snapped / scale
    }

    /// A length or percentage in px. Percentages are of `base`.
    pub(super) fn absolute(&self, value: &LengthPercentage, base: f32) -> f32 {
        match value {
            LengthPercentage::Length(length) => self.px(*length),
            LengthPercentage::Percentage(fraction) => {
                clamp_length(f64::from(*fraction) * f64::from(base))
            }
            LengthPercentage::Calc(calc) => clamp_length(
                f64::from(self.calc_px(calc)) + f64::from(calc.percentage) * f64::from(base),
            ),
        }
    }
}

/// `px` as a length that is not longer than [`MAX_LENGTH`]. What is not a
/// number becomes 0.
pub(super) fn clamp_length(px: f64) -> f32 {
    if px.is_nan() {
        0.0
    } else {
        (px as f32).clamp(-MAX_LENGTH, MAX_LENGTH)
    }
}

pub(super) const fn px(value: f32) -> LengthPercentage {
    LengthPercentage::Length(Length::Px(value))
}
