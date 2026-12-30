//! Values as CSS text.

use PropertyValue as V;

use super::PropertyValue;
use crate::css::{
    motion::{Easing, Iterations, TransitionProperty, write_animation_name},
    values::{
        BackgroundSize, BorderImageOutset, BorderImageWidth, FamilyName, FontFamily, FontSize,
        FontStretch, FontWeight, Gap, Image, LengthPercentage, LengthPercentageNone, LineHeight,
        Shadow, Spacing, TransformFunction, ZIndex, write_number, write_separated,
    },
};

impl PropertyValue {
    /// The value as Chromium's `getComputedStyle` writes it.
    ///
    /// Colors are written as `rgb(r, g, b)` or `rgba(r, g, b, a)`, lengths as
    /// `12px`, numbers with at most six significant digits, and keywords in
    /// lowercase.
    pub fn to_css(&self) -> String {
        let mut out = String::new();
        match self {
            V::Display(value) => out.push_str(value.as_str()),
            V::Position(value) => out.push_str(value.as_str()),
            V::BoxSizing(value) => out.push_str(value.as_str()),
            V::FlexDirection(value) => out.push_str(value.as_str()),
            V::FlexWrap(value) => out.push_str(value.as_str()),
            V::JustifyContent(value) => out.push_str(value.as_str()),
            V::AlignItems(value) => out.push_str(value.as_str()),
            V::AlignSelf(value) => out.push_str(value.as_str()),
            V::AlignContent(value) => out.push_str(value.as_str()),
            V::Overflow(value) => out.push_str(value.as_str()),
            V::Visibility(value) => out.push_str(value.as_str()),
            V::ScrollbarWidth(value) => out.push_str(value.as_str()),
            V::PointerEvents(value) => out.push_str(value.as_str()),
            V::Appearance(value) => out.push_str(value.as_str()),
            V::AccentColor(None) | V::CaretColor(None) => out.push_str("auto"),
            V::AccentColor(Some(color)) | V::CaretColor(Some(color)) => color.write_css(&mut out),
            V::Cursor(value) => out.push_str(value.as_str()),
            V::FontStyle(value) => out.push_str(value.as_str()),
            V::TextAlign(value) => out.push_str(value.as_str()),
            V::WhiteSpace(value) => out.push_str(value.as_str()),
            V::VerticalAlign(value) => out.push_str(value.as_str()),
            V::BorderStyle(value) => out.push_str(value.as_str()),
            V::RelativeFontWeight(value) => out.push_str(value.as_str()),
            V::ImageRendering(value) => out.push_str(value.as_str()),
            V::ObjectFit(value) => out.push_str(value.as_str()),
            V::Position2(position) => position.write_css(&mut out),
            V::Content(content) => content.write_css(&mut out),
            V::TextDecorationLine(line) => out.push_str(line.as_str()),
            V::LengthPercentage(value) => value.write_css(&mut out),
            V::LengthPercentageAuto(value) => value.write_css(&mut out),
            V::LengthPercentageNone(LengthPercentageNone::LengthPercentage(value))
            | V::FontSize(FontSize::LengthPercentage(value))
            | V::LineHeight(LineHeight::Length(value))
            | V::Gap(Gap::LengthPercentage(value))
            | V::Spacing(Spacing::Length(value)) => value.write_css(&mut out),
            V::LengthPercentageNone(LengthPercentageNone::None) => out.push_str("none"),
            V::Color(color) => color.write_css(&mut out),
            V::Number(number) | V::LineHeight(LineHeight::Number(number)) => {
                write_number(&mut out, *number)
            }
            V::FontWeight(FontWeight(number)) => write_number(&mut out, *number),
            V::Integer(integer) | V::ZIndex(ZIndex::Integer(integer)) => {
                out.push_str(&integer.to_string())
            }
            V::ZIndex(ZIndex::Auto) => out.push_str("auto"),
            V::FontStretch(FontStretch(percent)) => {
                write_number(&mut out, *percent);
                out.push('%');
            }
            V::FontSize(FontSize::Keyword(size)) => out.push_str(size.as_str()),
            V::FontSize(FontSize::Larger) => out.push_str("larger"),
            V::FontSize(FontSize::Smaller) => out.push_str("smaller"),
            V::LineHeight(LineHeight::Normal)
            | V::Gap(Gap::Normal)
            | V::Spacing(Spacing::Normal) => out.push_str("normal"),
            V::CornerRadius(radius) => radius.write_css(&mut out),
            V::Images(layers) => list(&mut out, layers, Image::write_css),
            V::Positions(layers) => list(&mut out, layers, LengthPercentage::write_css),
            V::BackgroundSizes(layers) => list(&mut out, layers, BackgroundSize::write_css),
            V::BackgroundRepeats(layers) => {
                list(&mut out, layers, |repeat, out| repeat.write_css(out))
            }
            V::BoxAreas(layers) => list(&mut out, layers, |area, out| out.push_str(area.as_str())),
            V::Image(image) => image.write_css(&mut out),
            V::BorderImageSlice(slice) => slice.write_css(&mut out),
            V::BorderImageWidths(sides) => BorderImageWidth::write_css(sides, &mut out),
            V::BorderImageOutsets(sides) => BorderImageOutset::write_css(sides, &mut out),
            V::BorderImageRepeat(repeat) => repeat.write_css(&mut out),
            V::Shadows(shadows) if shadows.is_empty() => out.push_str("none"),
            V::Shadows(shadows) => list(&mut out, shadows, Shadow::write_css),
            V::Transform(functions) if functions.is_empty() => out.push_str("none"),
            V::Transform(functions) => {
                write_separated(&mut out, " ", functions, TransformFunction::write_css);
            }
            V::Custom(text) => out.push_str(text),
            V::FontFamily(FontFamily(names)) => list(&mut out, names, FamilyName::write_css),
            V::Times(times) => list(&mut out, times, |seconds, out| {
                write_number(out, *seconds);
                out.push('s');
            }),
            V::Easings(easings) => list(&mut out, easings, Easing::write_css),
            V::TransitionProperties(properties) => {
                list(&mut out, properties, TransitionProperty::write_css)
            }
            V::TransitionBehaviors(behaviors) => list(&mut out, behaviors, |value, out| {
                out.push_str(value.as_str())
            }),
            V::AnimationNames(names) => list(&mut out, names, |name, out| {
                write_animation_name(out, name.as_deref())
            }),
            V::Iterations(counts) => list(&mut out, counts, Iterations::write_css),
            V::Directions(values) => {
                list(&mut out, values, |value, out| out.push_str(value.as_str()))
            }
            V::FillModes(values) => {
                list(&mut out, values, |value, out| out.push_str(value.as_str()))
            }
            V::PlayStates(values) => {
                list(&mut out, values, |value, out| out.push_str(value.as_str()))
            }
            V::ScrollBehavior(value) => out.push_str(value.as_str()),
        }
        out
    }
}

/// Writes `values` with `write`, separated by commas.
fn list<T>(out: &mut String, values: &[T], write: impl Fn(&T, &mut String)) {
    write_separated(out, ", ", values, write);
}
