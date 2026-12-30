//! Setting a property of a style from a declared value.

use super::{
    ComputedStyle, Units,
    current_color::{ACCENT, bit_of, resolve_color},
    units::{MEDIUM_FONT_SIZE, px},
};
use crate::{
    css::{
        PropertyId, PropertyValue,
        values::{
            AbsoluteSize, BackgroundSize, BorderImageOutset, BorderImageWidth, Color, FontSize,
            FontStretch, FontWeight, Layers, LineHeight, RelativeFontWeight, Spacing,
        },
    },
    limits::MAX_LENGTH,
};

/// How much `larger` and `smaller` scale the parent's font size.
const FONT_SIZE_STEP: f32 = 1.2;

impl ComputedStyle {
    /// Sets `property` to the computed form of `value`.
    ///
    /// Set `font-size` before the properties that use `em`, and `color`
    /// before those that take `currentcolor`. `units.em` is not read: the font
    /// size of the style itself is used.
    pub(in crate::style) fn apply(
        &mut self,
        property: &PropertyId,
        value: &PropertyValue,
        parent: &ComputedStyle,
        units: &Units,
    ) {
        use PropertyId as P;
        use PropertyValue as V;
        let units = Units {
            em: self.font_size,
            ..*units
        };
        if let Some(bit) = bit_of(property)
            && let V::Color(value) = value
        {
            self.set_current_color(bit, *value == Color::CurrentColor);
        }
        match (property, value) {
            (P::Display, V::Display(value)) => self.display = *value,
            (P::BoxSizing, V::BoxSizing(value)) => self.box_sizing = *value,
            (P::Width, V::LengthPercentageAuto(value)) => self.width = units.auto(value, true),
            (P::Height, V::LengthPercentageAuto(value)) => self.height = units.auto(value, true),
            (P::MinWidth, V::LengthPercentageAuto(value)) => {
                self.min_width = units.auto(value, true)
            }
            (P::MinHeight, V::LengthPercentageAuto(value)) => {
                self.min_height = units.auto(value, true)
            }
            (P::MaxWidth, V::LengthPercentageNone(value)) => self.max_width = units.maximum(value),
            (P::MaxHeight, V::LengthPercentageNone(value)) => {
                self.max_height = units.maximum(value)
            }
            (P::MarginTop, V::LengthPercentageAuto(value)) => {
                self.margin_top = units.auto(value, false)
            }
            (P::MarginRight, V::LengthPercentageAuto(value)) => {
                self.margin_right = units.auto(value, false)
            }
            (P::MarginBottom, V::LengthPercentageAuto(value)) => {
                self.margin_bottom = units.auto(value, false)
            }
            (P::MarginLeft, V::LengthPercentageAuto(value)) => {
                self.margin_left = units.auto(value, false)
            }
            (P::PaddingTop, V::LengthPercentage(value)) => {
                self.padding_top = units.length_percentage(value, true)
            }
            (P::PaddingRight, V::LengthPercentage(value)) => {
                self.padding_right = units.length_percentage(value, true)
            }
            (P::PaddingBottom, V::LengthPercentage(value)) => {
                self.padding_bottom = units.length_percentage(value, true)
            }
            (P::PaddingLeft, V::LengthPercentage(value)) => {
                self.padding_left = units.length_percentage(value, true)
            }
            (P::BorderTopWidth, V::LengthPercentage(value)) => {
                self.border_top_width = units.border_width(value)
            }
            (P::BorderRightWidth, V::LengthPercentage(value)) => {
                self.border_right_width = units.border_width(value)
            }
            (P::BorderBottomWidth, V::LengthPercentage(value)) => {
                self.border_bottom_width = units.border_width(value)
            }
            (P::BorderLeftWidth, V::LengthPercentage(value)) => {
                self.border_left_width = units.border_width(value)
            }
            (P::BorderTopStyle, V::BorderStyle(value)) => self.border_top_style = *value,
            (P::BorderRightStyle, V::BorderStyle(value)) => self.border_right_style = *value,
            (P::BorderBottomStyle, V::BorderStyle(value)) => self.border_bottom_style = *value,
            (P::BorderLeftStyle, V::BorderStyle(value)) => self.border_left_style = *value,
            (P::BorderTopColor, V::Color(value)) => {
                self.border_top_color = resolve_color(*value, self.color)
            }
            (P::BorderRightColor, V::Color(value)) => {
                self.border_right_color = resolve_color(*value, self.color)
            }
            (P::BorderBottomColor, V::Color(value)) => {
                self.border_bottom_color = resolve_color(*value, self.color)
            }
            (P::BorderLeftColor, V::Color(value)) => {
                self.border_left_color = resolve_color(*value, self.color)
            }
            (P::BorderTopLeftRadius, V::CornerRadius(value)) => {
                self.border_top_left_radius = units.corner(value)
            }
            (P::BorderTopRightRadius, V::CornerRadius(value)) => {
                self.border_top_right_radius = units.corner(value)
            }
            (P::BorderBottomRightRadius, V::CornerRadius(value)) => {
                self.border_bottom_right_radius = units.corner(value)
            }
            (P::BorderBottomLeftRadius, V::CornerRadius(value)) => {
                self.border_bottom_left_radius = units.corner(value)
            }
            (P::Position, V::Position(value)) => self.position = *value,
            (P::Top, V::LengthPercentageAuto(value)) => self.top = units.auto(value, false),
            (P::Right, V::LengthPercentageAuto(value)) => self.right = units.auto(value, false),
            (P::Bottom, V::LengthPercentageAuto(value)) => self.bottom = units.auto(value, false),
            (P::Left, V::LengthPercentageAuto(value)) => self.left = units.auto(value, false),
            (P::ZIndex, V::ZIndex(value)) => self.z_index = *value,
            (P::FlexDirection, V::FlexDirection(value)) => self.flex_direction = *value,
            (P::FlexWrap, V::FlexWrap(value)) => self.flex_wrap = *value,
            (P::FlexGrow, V::Number(value)) => self.flex_grow = *value,
            (P::FlexShrink, V::Number(value)) => self.flex_shrink = *value,
            (P::FlexBasis, V::LengthPercentageAuto(value)) => {
                self.flex_basis = units.auto(value, true)
            }
            (P::JustifyContent, V::JustifyContent(value)) => self.justify_content = *value,
            (P::AlignItems, V::AlignItems(value)) => self.align_items = *value,
            (P::AlignSelf, V::AlignSelf(value)) => self.align_self = *value,
            (P::AlignContent, V::AlignContent(value)) => self.align_content = *value,
            (P::RowGap, V::Gap(value)) => self.row_gap = units.gap(value),
            (P::ColumnGap, V::Gap(value)) => self.column_gap = units.gap(value),
            (P::Order, V::Integer(value)) => self.order = *value,
            (P::OverflowX, V::Overflow(value)) => self.overflow_x = *value,
            (P::OverflowY, V::Overflow(value)) => self.overflow_y = *value,
            (P::ScrollbarWidth, V::ScrollbarWidth(value)) => self.scrollbar_width = *value,
            (P::Visibility, V::Visibility(value)) => self.visibility = *value,
            (P::PointerEvents, V::PointerEvents(value)) => self.pointer_events = *value,
            (P::Cursor, V::Cursor(value)) => self.cursor = *value,
            (P::AccentColor, V::AccentColor(value)) => {
                self.set_current_color(ACCENT, *value == Some(Color::CurrentColor));
                self.accent_color = value.map(|value| resolve_color(value, self.color))
            }
            // `currentcolor` is stored as `auto`: both follow the color of the
            // element itself, also when they are inherited.
            (P::CaretColor, V::CaretColor(value)) => {
                self.caret_color = value.filter(|value| *value != Color::CurrentColor)
            }
            (P::Appearance, V::Appearance(value)) => set_rare!(self.appearance, value, *value),
            // `currentcolor` in `color` is the parent's color.
            (P::Color, V::Color(value)) => {
                self.color = resolve_color(*value, parent.color);
                self.recolor_accent();
            }
            (P::BackgroundColor, V::Color(value)) => {
                self.background_color = resolve_color(*value, self.color)
            }
            (P::BackgroundImage, V::Images(value)) => set_rare!(
                self.background_image,
                value,
                map_layers(value, |image| units.image(image))
            ),
            (P::BackgroundPositionX, V::Positions(value)) => set_rare!(
                self.background_position_x,
                value,
                map_layers(value, |value| units.length_percentage(value, false))
            ),
            (P::BackgroundPositionY, V::Positions(value)) => set_rare!(
                self.background_position_y,
                value,
                map_layers(value, |value| units.length_percentage(value, false))
            ),
            (P::BackgroundSize, V::BackgroundSizes(value)) => set_rare!(
                self.background_size,
                value,
                map_layers(value, |size| match size {
                    BackgroundSize::Size(width, height) => {
                        BackgroundSize::Size(units.auto(width, true), units.auto(height, true))
                    }
                    size => size.clone(),
                })
            ),
            (P::BackgroundRepeat, V::BackgroundRepeats(value)) => {
                set_rare!(self.background_repeat, value, value.clone())
            }
            (P::BackgroundOrigin, V::BoxAreas(value)) => {
                set_rare!(self.background_origin, value, value.clone())
            }
            (P::BackgroundClip, V::BoxAreas(value)) => {
                set_rare!(self.background_clip, value, value.clone())
            }
            (P::BorderImageSource, V::Image(value)) => {
                set_rare!(self.border_image_source, value, units.image(value))
            }
            (P::BorderImageSlice, V::BorderImageSlice(value)) => {
                set_rare!(self.border_image_slice, value, *value)
            }
            (P::BorderImageWidth, V::BorderImageWidths(value)) => set_rare!(
                self.border_image_width,
                &**value,
                (**value).clone().map(|side| match side {
                    BorderImageWidth::LengthPercentage(value) => {
                        BorderImageWidth::LengthPercentage(units.length_percentage(&value, true))
                    }
                    side => side,
                })
            ),
            (P::BorderImageOutset, V::BorderImageOutsets(value)) => set_rare!(
                self.border_image_outset,
                &**value,
                (**value).clone().map(|side| match side {
                    BorderImageOutset::Length(value) => {
                        BorderImageOutset::Length(units.length_percentage(&value, true))
                    }
                    side => side,
                })
            ),
            (P::BorderImageRepeat, V::BorderImageRepeat(value)) => {
                set_rare!(self.border_image_repeat, value, *value)
            }
            (P::BoxShadow, V::Shadows(value)) => set_rare!(
                self.box_shadow,
                value,
                value.iter().map(|shadow| units.shadow(shadow)).collect()
            ),
            (P::ImageRendering, V::ImageRendering(value)) => self.image_rendering = *value,
            (P::ObjectFit, V::ObjectFit(value)) => set_rare!(self.object_fit, value, *value),
            (P::Content, V::Content(value)) => set_rare!(self.content, value, value.clone()),
            (P::ObjectPosition, V::Position2(value)) => {
                set_rare!(self.object_position, value, units.position(value))
            }
            (P::Transform, V::Transform(value)) => set_rare!(
                self.transform,
                value,
                value
                    .iter()
                    .map(|function| function.map(|value| units.length_percentage(value, false)))
                    .collect()
            ),
            (P::TransformOrigin, V::Position2(value)) => {
                set_rare!(self.transform_origin, value, units.position(value))
            }
            (P::Opacity, V::Number(value)) => {
                set_rare!(self.opacity, value, value.clamp(0.0, 1.0))
            }
            (P::TransitionProperty, V::TransitionProperties(value)) => {
                set_rare!(self.transition_property, value, value.clone())
            }
            (P::TransitionDuration, V::Times(value)) => {
                set_rare!(self.transition_duration, value, value.clone())
            }
            (P::TransitionTimingFunction, V::Easings(value)) => {
                set_rare!(self.transition_timing_function, value, value.clone())
            }
            (P::TransitionDelay, V::Times(value)) => {
                set_rare!(self.transition_delay, value, value.clone())
            }
            (P::TransitionBehavior, V::TransitionBehaviors(value)) => {
                set_rare!(self.transition_behavior, value, value.clone())
            }
            (P::AnimationName, V::AnimationNames(value)) => {
                set_rare!(self.animation_name, value, value.clone())
            }
            (P::AnimationDuration, V::Times(value)) => {
                set_rare!(self.animation_duration, value, value.clone())
            }
            (P::AnimationTimingFunction, V::Easings(value)) => {
                set_rare!(self.animation_timing_function, value, value.clone())
            }
            (P::AnimationDelay, V::Times(value)) => {
                set_rare!(self.animation_delay, value, value.clone())
            }
            (P::AnimationIterationCount, V::Iterations(value)) => {
                set_rare!(self.animation_iteration_count, value, value.clone())
            }
            (P::AnimationDirection, V::Directions(value)) => {
                set_rare!(self.animation_direction, value, value.clone())
            }
            (P::AnimationFillMode, V::FillModes(value)) => {
                set_rare!(self.animation_fill_mode, value, value.clone())
            }
            (P::AnimationPlayState, V::PlayStates(value)) => {
                set_rare!(self.animation_play_state, value, value.clone())
            }
            (P::ScrollBehavior, V::ScrollBehavior(value)) => {
                set_rare!(self.scroll_behavior, value, *value)
            }
            (P::FontFamily, V::FontFamily(value)) => self.font_family = value.clone(),
            (P::FontSize, V::FontSize(value)) => {
                self.font_size = font_size(value, parent.font_size, &units)
            }
            (P::FontWeight, V::FontWeight(FontWeight(value))) => self.font_weight = *value,
            (P::FontWeight, V::RelativeFontWeight(value)) => {
                self.font_weight = relative_weight(*value, parent.font_weight)
            }
            (P::FontStyle, V::FontStyle(value)) => self.font_style = *value,
            (P::FontStretch, V::FontStretch(FontStretch(value))) => self.font_stretch = *value,
            (P::LineHeight, V::LineHeight(value)) => {
                self.line_height = match value {
                    LineHeight::Length(value) => {
                        LineHeight::Length(px(units.absolute(value, self.font_size).max(0.0)))
                    }
                    value => value.clone(),
                }
            }
            (P::LetterSpacing, V::Spacing(value)) => self.letter_spacing = spacing(value, &units),
            (P::WordSpacing, V::Spacing(value)) => self.word_spacing = spacing(value, &units),
            (P::TextAlign, V::TextAlign(value)) => self.text_align = *value,
            (P::TextDecorationLine, V::TextDecorationLine(value)) => {
                self.text_decoration_line = *value
            }
            (P::WhiteSpace, V::WhiteSpace(value)) => self.white_space = *value,
            (P::VerticalAlign, V::VerticalAlign(value)) => self.vertical_align = *value,
            // Parsing gives every property a value of its own type.
            _ => {}
        }
    }
}

/// The px of a `font-size` on a child of an element with the font size
/// `parent`.
fn font_size(value: &FontSize, parent: f32, units: &Units) -> f32 {
    let size = match value {
        FontSize::Keyword(size) => keyword_size(*size),
        FontSize::Larger => parent * FONT_SIZE_STEP,
        FontSize::Smaller => parent / FONT_SIZE_STEP,
        FontSize::LengthPercentage(value) => Units {
            em: parent,
            ..*units
        }
        .absolute(value, parent),
    };
    size.clamp(0.0, MAX_LENGTH)
}

/// The px of the font size keywords, as Chromium gives them for a medium of
/// 16 px.
fn keyword_size(size: AbsoluteSize) -> f32 {
    match size {
        AbsoluteSize::XxSmall => 9.0,
        AbsoluteSize::XSmall => 10.0,
        AbsoluteSize::Small => 13.0,
        AbsoluteSize::Medium => MEDIUM_FONT_SIZE,
        AbsoluteSize::Large => 18.0,
        AbsoluteSize::XLarge => 24.0,
        AbsoluteSize::XxLarge => 32.0,
        AbsoluteSize::XxxLarge => 48.0,
    }
}

/// The font weight of `bolder` or `lighter` under an element with the weight
/// `parent`, by the table of CSS Fonts.
fn relative_weight(relative: RelativeFontWeight, parent: f32) -> f32 {
    match relative {
        RelativeFontWeight::Bolder if parent < 350.0 => 400.0,
        RelativeFontWeight::Bolder if parent < 550.0 => 700.0,
        RelativeFontWeight::Bolder if parent < 900.0 => 900.0,
        RelativeFontWeight::Bolder => parent,
        RelativeFontWeight::Lighter if parent < 100.0 => parent,
        RelativeFontWeight::Lighter if parent < 550.0 => 100.0,
        RelativeFontWeight::Lighter if parent < 750.0 => 400.0,
        RelativeFontWeight::Lighter => 700.0,
    }
}

fn spacing(value: &Spacing, units: &Units) -> f32 {
    match value {
        Spacing::Normal => 0.0,
        Spacing::Length(value) => units.absolute(value, 0.0),
    }
}

/// The layers that `map` makes of `layers`. The list is shared if all of them
/// stay the same.
fn map_layers<T: Clone + PartialEq>(layers: &Layers<T>, map: impl Fn(&T) -> T) -> Layers<T> {
    let mapped = layers.map(map);
    if mapped == *layers {
        layers.clone()
    } else {
        mapped
    }
}
