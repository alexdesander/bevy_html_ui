//! Reading a property of a style as `getComputedStyle` gives it.

use std::sync::Arc;

use super::{
    ComputedStyle,
    units::{clamp_length, px},
};
use crate::{
    css::{
        PropertyId, PropertyValue,
        values::{
            FontSize, FontStretch, FontWeight, LineHeight, Position2, Shadow, Spacing,
            TransformFunction,
        },
    },
    paint::Transform,
};

impl ComputedStyle {
    /// The value of `property` for an element whose border box has the size
    /// `size`, in CSS px, as `getComputedStyle` gives it.
    ///
    /// This is the value of [`get`](Self::get), except that `transform` and
    /// `transform-origin` are resolved against the box.
    pub(crate) fn get_in(&self, property: &PropertyId, size: (f32, f32)) -> PropertyValue {
        match property {
            PropertyId::Transform if self.is_transformed() => self.transform_matrix(size),
            PropertyId::TransformOrigin => {
                let (x, y) = Transform::origin(self, size, 1.0);
                PropertyValue::Position2(Position2 { x: px(x), y: px(y) })
            }
            property => self.get(property),
        }
    }

    /// `transform` as one matrix, on a border box of `size` CSS px.
    fn transform_matrix(&self, size: (f32, f32)) -> PropertyValue {
        let matrix = Transform::of(self, size, 1.0).0;
        PropertyValue::Transform(Arc::new([TransformFunction::Matrix(matrix)]))
    }

    /// Whether `transform` holds a percentage of the box.
    fn transform_depends_on_box(&self) -> bool {
        let mut functions = self.rare.transform.iter();
        functions.any(TransformFunction::depends_on_box)
    }

    /// The value of `property` as `getComputedStyle` gives it, where that
    /// follows from the style alone.
    ///
    /// - A `line-height` number comes back as px.
    /// - A custom property comes back as its tokens, empty without a value.
    /// - A list of a property of background layers has one entry per layer.
    /// - `currentcolor` in a gradient or a shadow comes back as the color.
    pub fn get(&self, property: &PropertyId) -> PropertyValue {
        use PropertyId as P;
        use PropertyValue as V;
        let layers = self.rare.background_image.len();
        match property {
            P::Display => V::Display(self.display),
            P::BoxSizing => V::BoxSizing(self.box_sizing),
            P::Width => V::LengthPercentageAuto(self.width.clone()),
            P::Height => V::LengthPercentageAuto(self.height.clone()),
            P::MinWidth => V::LengthPercentageAuto(self.min_width.clone()),
            P::MinHeight => V::LengthPercentageAuto(self.min_height.clone()),
            P::MaxWidth => V::LengthPercentageNone(self.max_width.clone()),
            P::MaxHeight => V::LengthPercentageNone(self.max_height.clone()),
            P::MarginTop => V::LengthPercentageAuto(self.margin_top.clone()),
            P::MarginRight => V::LengthPercentageAuto(self.margin_right.clone()),
            P::MarginBottom => V::LengthPercentageAuto(self.margin_bottom.clone()),
            P::MarginLeft => V::LengthPercentageAuto(self.margin_left.clone()),
            P::PaddingTop => V::LengthPercentage(self.padding_top.clone()),
            P::PaddingRight => V::LengthPercentage(self.padding_right.clone()),
            P::PaddingBottom => V::LengthPercentage(self.padding_bottom.clone()),
            P::PaddingLeft => V::LengthPercentage(self.padding_left.clone()),
            P::BorderTopWidth => V::LengthPercentage(px(self.border_top_width)),
            P::BorderRightWidth => V::LengthPercentage(px(self.border_right_width)),
            P::BorderBottomWidth => V::LengthPercentage(px(self.border_bottom_width)),
            P::BorderLeftWidth => V::LengthPercentage(px(self.border_left_width)),
            P::BorderTopStyle => V::BorderStyle(self.border_top_style),
            P::BorderRightStyle => V::BorderStyle(self.border_right_style),
            P::BorderBottomStyle => V::BorderStyle(self.border_bottom_style),
            P::BorderLeftStyle => V::BorderStyle(self.border_left_style),
            P::BorderTopColor => V::Color(self.border_top_color),
            P::BorderRightColor => V::Color(self.border_right_color),
            P::BorderBottomColor => V::Color(self.border_bottom_color),
            P::BorderLeftColor => V::Color(self.border_left_color),
            P::BorderTopLeftRadius => V::CornerRadius(self.border_top_left_radius.clone()),
            P::BorderTopRightRadius => V::CornerRadius(self.border_top_right_radius.clone()),
            P::BorderBottomRightRadius => V::CornerRadius(self.border_bottom_right_radius.clone()),
            P::BorderBottomLeftRadius => V::CornerRadius(self.border_bottom_left_radius.clone()),
            P::Position => V::Position(self.position),
            P::Top => V::LengthPercentageAuto(self.top.clone()),
            P::Right => V::LengthPercentageAuto(self.right.clone()),
            P::Bottom => V::LengthPercentageAuto(self.bottom.clone()),
            P::Left => V::LengthPercentageAuto(self.left.clone()),
            P::ZIndex => V::ZIndex(self.z_index),
            P::FlexDirection => V::FlexDirection(self.flex_direction),
            P::FlexWrap => V::FlexWrap(self.flex_wrap),
            P::FlexGrow => V::Number(self.flex_grow),
            P::FlexShrink => V::Number(self.flex_shrink),
            P::FlexBasis => V::LengthPercentageAuto(self.flex_basis.clone()),
            P::JustifyContent => V::JustifyContent(self.justify_content),
            P::AlignItems => V::AlignItems(self.align_items),
            P::AlignSelf => V::AlignSelf(self.align_self),
            P::AlignContent => V::AlignContent(self.align_content),
            P::RowGap => V::Gap(self.row_gap.clone()),
            P::ColumnGap => V::Gap(self.column_gap.clone()),
            P::Order => V::Integer(self.order),
            P::OverflowX => V::Overflow(self.overflow_x),
            P::OverflowY => V::Overflow(self.overflow_y),
            P::ScrollbarWidth => V::ScrollbarWidth(self.scrollbar_width),
            P::Visibility => V::Visibility(self.visibility),
            P::PointerEvents => V::PointerEvents(self.pointer_events),
            P::Cursor => V::Cursor(self.cursor),
            P::AccentColor => V::AccentColor(self.accent_color),
            P::CaretColor => V::Color(self.caret_color.unwrap_or(self.color)),
            P::Appearance => V::Appearance(self.rare.appearance),
            P::Color => V::Color(self.color),
            P::BackgroundColor => V::Color(self.background_color),
            P::BackgroundImage => V::Images(
                self.rare
                    .background_image
                    .map(|image| self.recolored(image)),
            ),
            P::BackgroundPositionX => V::Positions(self.rare.background_position_x.cycled(layers)),
            P::BackgroundPositionY => V::Positions(self.rare.background_position_y.cycled(layers)),
            P::BackgroundSize => V::BackgroundSizes(self.rare.background_size.cycled(layers)),
            P::BackgroundRepeat => V::BackgroundRepeats(self.rare.background_repeat.cycled(layers)),
            P::BackgroundOrigin => V::BoxAreas(self.rare.background_origin.cycled(layers)),
            P::BackgroundClip => V::BoxAreas(self.rare.background_clip.cycled(layers)),
            P::BorderImageSource => V::Image(self.recolored(&self.rare.border_image_source)),
            P::BorderImageSlice => V::BorderImageSlice(self.rare.border_image_slice),
            P::BorderImageWidth => {
                V::BorderImageWidths(Arc::new(self.rare.border_image_width.clone()))
            }
            P::BorderImageOutset => {
                V::BorderImageOutsets(Arc::new(self.rare.border_image_outset.clone()))
            }
            P::BorderImageRepeat => V::BorderImageRepeat(self.rare.border_image_repeat),
            P::BoxShadow => V::Shadows(
                self.rare
                    .box_shadow
                    .iter()
                    .map(|shadow| Shadow {
                        color: self.color_of(shadow.color),
                        ..shadow.clone()
                    })
                    .collect(),
            ),
            P::ImageRendering => V::ImageRendering(self.image_rendering),
            P::ObjectFit => V::ObjectFit(self.rare.object_fit),
            P::Content => V::Content(self.rare.content.clone()),
            P::ObjectPosition => V::Position2(self.rare.object_position.clone()),
            P::Transform if self.is_transformed() && !self.transform_depends_on_box() => {
                self.transform_matrix((0.0, 0.0))
            }
            P::Transform => V::Transform(self.rare.transform.clone()),
            P::TransformOrigin => V::Position2(self.rare.transform_origin.clone()),
            P::Opacity => V::Number(self.rare.opacity),
            P::TransitionProperty => V::TransitionProperties(self.rare.transition_property.clone()),
            P::TransitionDuration => V::Times(self.rare.transition_duration.clone()),
            P::TransitionTimingFunction => V::Easings(self.rare.transition_timing_function.clone()),
            P::TransitionDelay => V::Times(self.rare.transition_delay.clone()),
            P::TransitionBehavior => V::TransitionBehaviors(self.rare.transition_behavior.clone()),
            P::AnimationName => V::AnimationNames(self.rare.animation_name.clone()),
            P::AnimationDuration => V::Times(self.rare.animation_duration.clone()),
            P::AnimationTimingFunction => V::Easings(self.rare.animation_timing_function.clone()),
            P::AnimationDelay => V::Times(self.rare.animation_delay.clone()),
            P::AnimationIterationCount => {
                V::Iterations(self.rare.animation_iteration_count.clone())
            }
            P::AnimationDirection => V::Directions(self.rare.animation_direction.clone()),
            P::AnimationFillMode => V::FillModes(self.rare.animation_fill_mode.clone()),
            P::AnimationPlayState => V::PlayStates(self.rare.animation_play_state.clone()),
            P::ScrollBehavior => V::ScrollBehavior(self.rare.scroll_behavior),
            P::FontFamily => V::FontFamily(self.font_family.clone()),
            P::FontSize => V::FontSize(FontSize::LengthPercentage(px(self.font_size))),
            P::FontWeight => V::FontWeight(FontWeight(self.font_weight)),
            P::FontStyle => V::FontStyle(self.font_style),
            P::FontStretch => V::FontStretch(FontStretch(self.font_stretch)),
            P::LineHeight => V::LineHeight(match &self.line_height {
                LineHeight::Number(number) => LineHeight::Length(px(clamp_length(
                    f64::from(*number) * f64::from(self.font_size),
                ))),
                line_height => line_height.clone(),
            }),
            P::LetterSpacing if self.letter_spacing == 0.0 => V::Spacing(Spacing::Normal),
            P::LetterSpacing => V::Spacing(Spacing::Length(px(self.letter_spacing))),
            P::WordSpacing => V::Spacing(Spacing::Length(px(self.word_spacing))),
            P::TextAlign => V::TextAlign(self.text_align),
            P::TextDecorationLine => V::TextDecorationLine(self.text_decoration_line),
            P::WhiteSpace => V::WhiteSpace(self.white_space),
            P::VerticalAlign => V::VerticalAlign(self.vertical_align),
            P::Custom(name) => V::Custom(self.custom.get(name).unwrap_or_default().into()),
        }
    }
}
