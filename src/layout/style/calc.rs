//! Percentages and `calc()` in taffy.
//!
//! taffy would resolve a percentage itself, without truncating the result to a
//! layout unit as Chromium does. So a percentage reaches taffy as a `calc()`
//! handle, like a real `calc()`. The handle names the box and the property.
//! taffy gives it back when it knows the size that the percentage refers to,
//! and [`resolve_calc`] reads the value from the style.

use super::used::{borders, extent, layout_unit, margin, paddings};
use crate::{
    css::values::{BoxSizing, Gap, LengthPercentage, LengthPercentageAuto, LengthPercentageNone},
    layout::BoxId,
    style::ComputedStyle,
};

/// The properties that can hold a percentage or a `calc()`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(in crate::layout) enum Slot {
    Width = 1,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    MarginTop,
    MarginRight,
    MarginBottom,
    MarginLeft,
    PaddingTop,
    PaddingRight,
    PaddingBottom,
    PaddingLeft,
    Top,
    Right,
    Bottom,
    Left,
    FlexBasis,
    RowGap,
    ColumnGap,
    /// The used width of an in-flow root with `width: auto`.
    RootWidth,
}

impl Slot {
    const ALL: [Slot; 22] = [
        Slot::Width,
        Slot::Height,
        Slot::MinWidth,
        Slot::MinHeight,
        Slot::MaxWidth,
        Slot::MaxHeight,
        Slot::MarginTop,
        Slot::MarginRight,
        Slot::MarginBottom,
        Slot::MarginLeft,
        Slot::PaddingTop,
        Slot::PaddingRight,
        Slot::PaddingBottom,
        Slot::PaddingLeft,
        Slot::Top,
        Slot::Right,
        Slot::Bottom,
        Slot::Left,
        Slot::FlexBasis,
        Slot::RowGap,
        Slot::ColumnGap,
        Slot::RootWidth,
    ];

    /// The value of the property in `style`, if it is a percentage or a
    /// `calc()`: its px, and its fraction of the size that percentages refer
    /// to.
    fn terms(self, style: &ComputedStyle) -> Option<(f32, f32)> {
        let value = match self {
            Slot::Width => auto_value(&style.width),
            Slot::Height => auto_value(&style.height),
            Slot::MinWidth => auto_value(&style.min_width),
            Slot::MinHeight => auto_value(&style.min_height),
            Slot::MaxWidth => none_value(&style.max_width),
            Slot::MaxHeight => none_value(&style.max_height),
            Slot::MarginTop => auto_value(&style.margin_top),
            Slot::MarginRight => auto_value(&style.margin_right),
            Slot::MarginBottom => auto_value(&style.margin_bottom),
            Slot::MarginLeft => auto_value(&style.margin_left),
            Slot::PaddingTop => Some(&style.padding_top),
            Slot::PaddingRight => Some(&style.padding_right),
            Slot::PaddingBottom => Some(&style.padding_bottom),
            Slot::PaddingLeft => Some(&style.padding_left),
            Slot::Top => auto_value(&style.top),
            Slot::Right => auto_value(&style.right),
            Slot::Bottom => auto_value(&style.bottom),
            Slot::Left => auto_value(&style.left),
            Slot::FlexBasis => auto_value(&style.flex_basis),
            Slot::RowGap => gap_value(&style.row_gap),
            Slot::ColumnGap => gap_value(&style.column_gap),
            Slot::RootWidth => None,
        };
        match value? {
            LengthPercentage::Length(_) => None,
            LengthPercentage::Percentage(fraction) => Some((0.0, *fraction)),
            LengthPercentage::Calc(calc) => Some((calc.px, calc.percentage)),
        }
    }

    /// Whether the used value of the property cannot be negative.
    fn non_negative(self) -> bool {
        !matches!(
            self,
            Slot::MarginTop
                | Slot::MarginRight
                | Slot::MarginBottom
                | Slot::MarginLeft
                | Slot::Top
                | Slot::Right
                | Slot::Bottom
                | Slot::Left
        )
    }
}

fn auto_value(value: &LengthPercentageAuto) -> Option<&LengthPercentage> {
    match value {
        LengthPercentageAuto::LengthPercentage(value) => Some(value),
        LengthPercentageAuto::Auto => None,
    }
}

fn none_value(value: &LengthPercentageNone) -> Option<&LengthPercentage> {
    match value {
        LengthPercentageNone::LengthPercentage(value) => Some(value),
        LengthPercentageNone::None => None,
    }
}

fn gap_value(value: &Gap) -> Option<&LengthPercentage> {
    match value {
        Gap::LengthPercentage(value) => Some(value),
        Gap::Normal => None,
    }
}

/// The handle for the value of `slot` in the style of the box `id`. It is no
/// real pointer. Its low three bits are clear, as taffy puts a tag there.
pub(super) fn handle(id: BoxId, slot: Slot) -> *const () {
    let value = ((id.index() << 8) | slot as usize) << 3;
    std::ptr::without_provenance(value)
}

/// The box and property that a handle names.
pub(in crate::layout) fn decode(handle: *const ()) -> Option<(BoxId, Slot)> {
    let value = handle.addr() >> 3;
    // `ALL` is in the order of the numbers, which start at 1.
    let slot = *Slot::ALL.get((value & 0xFF).checked_sub(1)?)?;
    Some((BoxId::from_index(value >> 8)?, slot))
}

/// The value of `slot` in `style`, truncated to a layout unit as in Chromium.
/// Percentages refer to `basis`.
///
/// A computed `calc()` holds only px and a percentage. Other units were
/// resolved when styling.
pub(in crate::layout) fn resolve_calc(style: &ComputedStyle, slot: Slot, basis: f32) -> f32 {
    if slot == Slot::RootWidth {
        return root_width(style, basis);
    }
    let Some((px, fraction)) = slot.terms(style) else {
        return 0.0;
    };
    let value = layout_unit(px + fraction * basis);
    if !value.is_finite() {
        0.0
    } else if slot.non_negative() {
        value.max(0.0)
    } else {
        value
    }
}

/// The width of a root of `style` with `width: auto`, in the terms of its
/// `box-sizing`. With its margins it fills `basis`, the width of the viewport,
/// as any block-level box does.
fn root_width(style: &ComputedStyle, basis: f32) -> f32 {
    let mut taken =
        margin(&style.margin_left, Some(basis)) + margin(&style.margin_right, Some(basis));
    if style.box_sizing == BoxSizing::ContentBox {
        let around = paddings(style, Some(basis)) + borders(style);
        taken += around.horizontal_components().sum();
    }
    extent(basis - taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calc_handle_names_its_box_and_property_with_taffys_tag_bits_clear() {
        for index in [0, 1, 255, 65_535] {
            for slot in Slot::ALL {
                let id = BoxId::from_index(index).unwrap();
                let handle = handle(id, slot);
                assert_eq!(handle.addr() & 0b111, 0);
                assert_ne!(handle.addr(), 0);
                assert_eq!(decode(handle), Some((id, slot)));
            }
        }
        assert_eq!(decode(std::ptr::without_provenance(8 << 8)), None);
    }
}
