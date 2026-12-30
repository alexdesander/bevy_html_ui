//! Used values: lengths of a style in CSS px, resolved against the size that
//! their percentages refer to.
//!
//! Chromium lays out in 64ths of a px. Lengths are truncated to those, see
//! [`layout_unit`].

use taffy::Rect;

use crate::{
    css::values::{Length, LengthPercentage, LengthPercentageAuto, Position},
    style::ComputedStyle,
};

/// `value` truncated to a 64th of a px.
pub(crate) fn layout_unit(value: f32) -> f32 {
    (value * 64.0).trunc() / 64.0
}

/// `value` if it is finite and not negative, else 0: a size that layout can
/// use.
pub(crate) fn extent(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// A computed length in px, truncated to a layout unit. Computed lengths are
/// always px, as other units were resolved when styling.
pub(super) fn px(length: Length) -> f32 {
    match length {
        Length::Px(value) => layout_unit(value),
        _ => 0.0,
    }
}

/// The used value of `value`, truncated to a layout unit as in Chromium.
///
/// Percentages refer to `basis`. If that is `None`, because the size is not
/// definite, they are 0.
pub(in crate::layout) fn used(value: &LengthPercentage, basis: Option<f32>) -> f32 {
    let resolved = match value {
        LengthPercentage::Length(length) => return px(*length),
        LengthPercentage::Percentage(fraction) => layout_unit(fraction * basis.unwrap_or(0.0)),
        LengthPercentage::Calc(calc) => {
            layout_unit(calc.px + calc.percentage * basis.unwrap_or(0.0))
        }
    };
    if resolved.is_finite() { resolved } else { 0.0 }
}

/// The [used value](used) of a margin. `auto` is 0.
pub(in crate::layout) fn margin(value: &LengthPercentageAuto, basis: Option<f32>) -> f32 {
    match value {
        LengthPercentageAuto::Auto => 0.0,
        LengthPercentageAuto::LengthPercentage(value) => used(value, basis),
    }
}

/// The [used value](used) of a padding. A `calc()` below 0 is 0.
pub(in crate::layout) fn padding(value: &LengthPercentage, basis: Option<f32>) -> f32 {
    used(value, basis).max(0.0)
}

/// The used [paddings](padding) of `style`.
pub(crate) fn paddings(style: &ComputedStyle, basis: Option<f32>) -> Rect<f32> {
    Rect {
        left: padding(&style.padding_left, basis),
        right: padding(&style.padding_right, basis),
        top: padding(&style.padding_top, basis),
        bottom: padding(&style.padding_bottom, basis),
    }
}

/// The border widths of `style`.
pub(crate) fn borders(style: &ComputedStyle) -> Rect<f32> {
    Rect {
        left: style.border_left_width,
        right: style.border_right_width,
        top: style.border_top_width,
        bottom: style.border_bottom_width,
    }
}

/// How far `position: relative` moves a box of `style` right and down.
///
/// `left` and `top` win over `right` and `bottom`. Percentages refer to the
/// containing block, which is `width` wide and, if its height is definite,
/// `height` tall. Percentages of an indefinite height are `auto`.
pub(in crate::layout) fn relative_offset(
    style: &ComputedStyle,
    width: f32,
    height: Option<f32>,
) -> (f32, f32) {
    if style.position != Position::Relative {
        return (0.0, 0.0);
    }
    let axis = |start: &LengthPercentageAuto, end: &LengthPercentageAuto, basis: Option<f32>| {
        let inset = |value: &LengthPercentageAuto| match value {
            LengthPercentageAuto::LengthPercentage(value)
                if basis.is_some() || matches!(value, LengthPercentage::Length(_)) =>
            {
                Some(used(value, basis))
            }
            _ => None,
        };
        inset(start)
            .or_else(|| inset(end).map(|end| -end))
            .unwrap_or(0.0)
    };
    (
        axis(&style.left, &style.right, Some(width)),
        axis(&style.top, &style.bottom, height),
    )
}

/// How far a root in flow moves right by its `auto` margins, as CSS 2 section
/// 10.3.3 resolves them for a block-level box.
///
/// taffy places the root with `auto` margins as 0. `basis` is the width of the
/// viewport, and `width` that of the border box of the root. The space that is
/// left goes to the `auto` margins:
///
/// - Two of them share it. The left half is truncated to a layout unit, as in
///   Chromium.
/// - A single one takes all of it.
/// - If the space is negative, they are 0. A box without `auto` margins keeps
///   its left margin.
pub(in crate::layout) fn root_margin_shift(style: &ComputedStyle, basis: f32, width: f32) -> f32 {
    let (left, right) = (&style.margin_left, &style.margin_right);
    let remaining = basis - width - margin(left, Some(basis)) - margin(right, Some(basis));
    if !remaining.is_finite() || remaining <= 0.0 {
        return 0.0;
    }
    use LengthPercentageAuto::Auto;
    match (left, right) {
        (Auto, Auto) => layout_unit(remaining / 2.0),
        (Auto, _) => remaining,
        _ => 0.0,
    }
}
