//! Colors that computed to `currentcolor`.
//!
//! A style stores such a color resolved, and remembers in one bit per
//! property that it was the keyword. A child that inherits the property
//! inherits the keyword and resolves it to its own `color`.

use super::ComputedStyle;
use crate::css::{
    PropertyId,
    values::{Color, Image},
};

/// The color properties that can compute to `currentcolor`, in the order of
/// their bits in [`ComputedStyle::current_color`].
///
/// `accent-color` is not among them: it inherits, so its bit [`ACCENT`]
/// follows other rules.
const PROPERTIES: [PropertyId; 5] = [
    PropertyId::BorderTopColor,
    PropertyId::BorderRightColor,
    PropertyId::BorderBottomColor,
    PropertyId::BorderLeftColor,
    PropertyId::BackgroundColor,
];

/// The bits of the four border colors.
const BORDERS: u8 = 0b1111;

/// The bit of `accent-color`.
pub(super) const ACCENT: u8 = 1 << PROPERTIES.len();

/// The bit of `property` if it is one of [`PROPERTIES`].
pub(super) fn bit_of(property: &PropertyId) -> Option<u8> {
    let position = PROPERTIES.iter().position(|color| color == property)?;
    Some(1 << position)
}

/// `color`, or `current` for `currentcolor`.
pub(in crate::style) fn resolve_color(color: Color, current: Color) -> Color {
    match color {
        Color::CurrentColor => current,
        color => color,
    }
}

impl ComputedStyle {
    /// Whether the color with the bit `bit` computed to `currentcolor`.
    pub(super) fn has_current_color(&self, bit: u8) -> bool {
        self.current_color & bit != 0
    }

    /// Notes whether the color with the bit `bit` computed to `currentcolor`.
    pub(super) fn set_current_color(&mut self, bit: u8, is_current: bool) {
        self.current_color &= !bit;
        if is_current {
            self.current_color |= bit;
        }
    }

    /// Whether `property`, a color, computed to `currentcolor`.
    pub(in crate::style) fn is_current_color(&self, property: &PropertyId) -> bool {
        bit_of(property).is_some_and(|bit| self.has_current_color(bit))
    }

    /// Whether `accent-color` computed to `currentcolor`.
    pub(in crate::style) fn accent_follows_color(&self) -> bool {
        self.has_current_color(ACCENT)
    }

    /// Resolves `accent-color` again if it is `currentcolor`.
    pub(super) fn recolor_accent(&mut self) {
        if self.accent_follows_color() {
            self.accent_color = Some(self.color);
        }
    }

    /// Sets the border colors to `currentcolor`.
    pub(super) fn reset_border_colors(&mut self) {
        self.border_top_color = self.color;
        self.border_right_color = self.color;
        self.border_bottom_color = self.color;
        self.border_left_color = self.color;
        self.current_color |= BORDERS;
    }

    /// Resolves the colors of [`PROPERTIES`] that are `currentcolor` again,
    /// after the element's `color` changed.
    pub(in crate::style) fn recolor(&mut self) {
        let color = self.color;
        for (position, property) in PROPERTIES.iter().enumerate() {
            if self.has_current_color(1 << position) {
                match property {
                    PropertyId::BorderTopColor => self.border_top_color = color,
                    PropertyId::BorderRightColor => self.border_right_color = color,
                    PropertyId::BorderBottomColor => self.border_bottom_color = color,
                    PropertyId::BorderLeftColor => self.border_left_color = color,
                    _ => self.background_color = color,
                }
            }
        }
    }

    /// `color`, or the element's color for `currentcolor`.
    pub(crate) fn color_of(&self, color: Color) -> Color {
        resolve_color(color, self.color)
    }

    /// `image` with the element's color for `currentcolor`.
    pub(super) fn recolored(&self, image: &Image) -> Image {
        image.map(|value, _| value.clone(), |color| self.color_of(color))
    }
}
