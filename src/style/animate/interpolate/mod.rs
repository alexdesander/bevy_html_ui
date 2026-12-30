//! The value between two computed values of a property, as Chromium
//! interpolates it.
//!
//! `values.rs` interpolates each type of value, and `transform.rs` lists of
//! transform functions.

mod transform;
mod values;

use crate::css::{
    PropertyId, PropertyValue,
    values::{
        Display, FontSize, FontStretch, FontWeight, Gap, LengthPercentageAuto,
        LengthPercentageNone, LineHeight, Spacing, Visibility, ZIndex,
    },
};
use transform::transform;
use values::{
    background_size, color, corner, integer, layers, length, number, position, px, px_of, shadows,
};

/// The value of `property` at `progress` on the way from `from` to `to`.
///
/// 0 gives `from` and 1 gives `to`. An easing function may go beyond both.
///
/// - Numbers, lengths, percentages, colors, transforms, shadows and lists of
///   layers interpolate as CSS says. Integers are rounded.
/// - `visibility` is `visible` on the whole way if one end is.
/// - All other values flip from `from` to `to` halfway: keywords, `auto` and
///   lists that do not match.
pub fn interpolate(
    property: &PropertyId,
    from: &PropertyValue,
    to: &PropertyValue,
    progress: f64,
) -> PropertyValue {
    let progress = if progress.is_finite() { progress } else { 0.0 };
    if from == to {
        return from.clone();
    }
    smooth(property, from, to, progress).unwrap_or_else(|| {
        if progress < 0.5 {
            from.clone()
        } else {
            to.clone()
        }
    })
}

/// Whether `property` interpolates from `from` to `to` and does not flip.
///
/// Without `allow-discrete`, a transition needs this. `display` always counts
/// as discrete.
pub(super) fn transitionable(
    property: &PropertyId,
    from: &PropertyValue,
    to: &PropertyValue,
) -> bool {
    !matches!(from, PropertyValue::Display(_)) && smooth(property, from, to, 0.5).is_some()
}

/// The value of `property` at `progress`, or none where it flips between the
/// two values.
fn smooth(
    property: &PropertyId,
    from: &PropertyValue,
    to: &PropertyValue,
    progress: f64,
) -> Option<PropertyValue> {
    use PropertyValue as V;
    let non_negative = is_non_negative(property);
    match (from, to) {
        (V::Display(a), V::Display(b)) => display(*a, *b, progress).map(V::Display),
        (V::Visibility(a), V::Visibility(b)) => visibility(*a, *b, progress).map(V::Visibility),
        (V::Number(a), V::Number(b)) => {
            let value = number(*a, *b, progress);
            Some(V::Number(if non_negative { value.max(0.0) } else { value }))
        }
        (V::Integer(a), V::Integer(b)) => Some(V::Integer(integer(*a, *b, progress))),
        (V::ZIndex(ZIndex::Integer(a)), V::ZIndex(ZIndex::Integer(b))) => {
            Some(V::ZIndex(ZIndex::Integer(integer(*a, *b, progress))))
        }
        (V::FontWeight(FontWeight(a)), V::FontWeight(FontWeight(b))) => Some(V::FontWeight(
            FontWeight(number(*a, *b, progress).clamp(1.0, 1000.0)),
        )),
        (V::FontStretch(FontStretch(a)), V::FontStretch(FontStretch(b))) => Some(V::FontStretch(
            FontStretch(number(*a, *b, progress).max(0.0)),
        )),
        (
            V::FontSize(FontSize::LengthPercentage(a)),
            V::FontSize(FontSize::LengthPercentage(b)),
        ) => {
            length(a, b, progress, true).map(|value| V::FontSize(FontSize::LengthPercentage(value)))
        }
        (V::Color(a), V::Color(b)) => color(*a, *b, progress).map(V::Color),
        // `auto` does not match these two, so it flips.
        (V::CaretColor(Some(a)), V::CaretColor(Some(b))) => {
            color(*a, *b, progress).map(|value| V::CaretColor(Some(value)))
        }
        (V::AccentColor(Some(a)), V::AccentColor(Some(b))) => {
            color(*a, *b, progress).map(|value| V::AccentColor(Some(value)))
        }
        (V::LengthPercentage(a), V::LengthPercentage(b)) => {
            length(a, b, progress, non_negative).map(V::LengthPercentage)
        }
        (
            V::LengthPercentageAuto(LengthPercentageAuto::LengthPercentage(a)),
            V::LengthPercentageAuto(LengthPercentageAuto::LengthPercentage(b)),
        ) => length(a, b, progress, non_negative)
            .map(|value| V::LengthPercentageAuto(LengthPercentageAuto::LengthPercentage(value))),
        (
            V::LengthPercentageNone(LengthPercentageNone::LengthPercentage(a)),
            V::LengthPercentageNone(LengthPercentageNone::LengthPercentage(b)),
        ) => length(a, b, progress, non_negative)
            .map(|value| V::LengthPercentageNone(LengthPercentageNone::LengthPercentage(value))),
        (V::Gap(Gap::LengthPercentage(a)), V::Gap(Gap::LengthPercentage(b))) => {
            length(a, b, progress, true).map(|value| V::Gap(Gap::LengthPercentage(value)))
        }
        (V::Spacing(a), V::Spacing(b)) => spacing(a, b, progress).map(V::Spacing),
        (V::LineHeight(LineHeight::Number(a)), V::LineHeight(LineHeight::Number(b))) => Some(
            V::LineHeight(LineHeight::Number(number(*a, *b, progress).max(0.0))),
        ),
        (V::LineHeight(LineHeight::Length(a)), V::LineHeight(LineHeight::Length(b))) => {
            length(a, b, progress, true).map(|value| V::LineHeight(LineHeight::Length(value)))
        }
        (V::CornerRadius(a), V::CornerRadius(b)) => corner(a, b, progress).map(V::CornerRadius),
        (V::Position2(a), V::Position2(b)) => position(a, b, progress).map(V::Position2),
        (V::Positions(a), V::Positions(b)) => {
            layers(a, b, |a, b| length(a, b, progress, false)).map(V::Positions)
        }
        (V::BackgroundSizes(a), V::BackgroundSizes(b)) => {
            layers(a, b, |a, b| background_size(a, b, progress)).map(V::BackgroundSizes)
        }
        (V::Shadows(a), V::Shadows(b)) => shadows(a, b, progress).map(V::Shadows),
        (V::Transform(a), V::Transform(b)) => transform(a, b, progress).map(V::Transform),
        _ => None,
    }
}

/// `display` between `a` and `b`: the one that is not `none`, so that the box
/// is there on the whole way.
fn display(a: Display, b: Display, progress: f64) -> Option<Display> {
    let is_between = progress > 0.0 && progress < 1.0;
    match (a, b) {
        (Display::None, Display::None) => None,
        (Display::None, shown) | (shown, Display::None) => is_between.then_some(shown),
        _ => None,
    }
}

fn visibility(a: Visibility, b: Visibility, progress: f64) -> Option<Visibility> {
    let is_between = progress > 0.0 && progress < 1.0;
    let is_visible = a == Visibility::Visible || b == Visibility::Visible;
    (is_visible && is_between).then_some(Visibility::Visible)
}

fn spacing(a: &Spacing, b: &Spacing, progress: f64) -> Option<Spacing> {
    let side = |spacing: &Spacing| match spacing {
        Spacing::Normal => Some(0.0),
        Spacing::Length(value) => px_of(value),
    };
    Some(Spacing::Length(px(number(side(a)?, side(b)?, progress))))
}

/// Whether the values of `property` are never negative. Then the result is
/// clamped, because an easing function can go beyond the ends.
fn is_non_negative(property: &PropertyId) -> bool {
    use PropertyId as P;
    matches!(
        property,
        P::Width
            | P::Height
            | P::MinWidth
            | P::MinHeight
            | P::MaxWidth
            | P::MaxHeight
            | P::PaddingTop
            | P::PaddingRight
            | P::PaddingBottom
            | P::PaddingLeft
            | P::BorderTopWidth
            | P::BorderRightWidth
            | P::BorderBottomWidth
            | P::BorderLeftWidth
            | P::FlexGrow
            | P::FlexShrink
            | P::FlexBasis
            | P::Opacity
            | P::BackgroundSize
    )
}
