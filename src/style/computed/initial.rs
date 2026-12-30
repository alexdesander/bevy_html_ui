//! The initial value of every property.
//!
//! Those of the rare properties are in the table of `mod.rs`.

use std::sync::{Arc, LazyLock};

use super::{
    ComputedStyle, Rare, RareStyle,
    units::{MEDIUM_FONT_SIZE, px},
};
use crate::css::{
    PropertyId, PropertyValue,
    values::{
        AlignContent, AlignItems, AlignSelf, BorderStyle, BoxSizing, Color, CornerRadius, Cursor,
        Display, FlexDirection, FlexWrap, FontFamily, FontStyle, Gap, ImageRendering,
        JustifyContent, LengthPercentageAuto, LengthPercentageNone, LineHeight, Overflow,
        PointerEvents, Position, ScrollbarWidth, TextAlign, TextDecorationLine, VerticalAlign,
        Visibility, WhiteSpace, ZIndex,
    },
};

const SQUARE: CornerRadius = CornerRadius {
    horizontal: px(0.0),
    vertical: px(0.0),
};
const AUTO: LengthPercentageAuto = LengthPercentageAuto::Auto;
const ZERO: LengthPercentageAuto = LengthPercentageAuto::LengthPercentage(px(0.0));

/// `medium`, the initial border width, in px.
const MEDIUM_BORDER: f32 = 3.0;

impl ComputedStyle {
    /// The initial values of every property.
    pub fn initial() -> &'static ComputedStyle {
        static INITIAL: LazyLock<ComputedStyle> = LazyLock::new(|| ComputedStyle {
            display: Display::Inline,
            box_sizing: BoxSizing::ContentBox,
            width: AUTO,
            height: AUTO,
            min_width: AUTO,
            min_height: AUTO,
            max_width: LengthPercentageNone::None,
            max_height: LengthPercentageNone::None,
            margin_top: ZERO,
            margin_right: ZERO,
            margin_bottom: ZERO,
            margin_left: ZERO,
            padding_top: px(0.0),
            padding_right: px(0.0),
            padding_bottom: px(0.0),
            padding_left: px(0.0),
            // 0 rather than `medium`, because the initial style is `none`.
            border_top_width: 0.0,
            border_right_width: 0.0,
            border_bottom_width: 0.0,
            border_left_width: 0.0,
            border_top_style: BorderStyle::None,
            border_right_style: BorderStyle::None,
            border_bottom_style: BorderStyle::None,
            border_left_style: BorderStyle::None,
            border_top_color: Color::BLACK,
            border_right_color: Color::BLACK,
            border_bottom_color: Color::BLACK,
            border_left_color: Color::BLACK,
            border_top_left_radius: SQUARE,
            border_top_right_radius: SQUARE,
            border_bottom_right_radius: SQUARE,
            border_bottom_left_radius: SQUARE,
            position: Position::Static,
            top: AUTO,
            right: AUTO,
            bottom: AUTO,
            left: AUTO,
            z_index: ZIndex::Auto,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Nowrap,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: AUTO,
            justify_content: JustifyContent::Normal,
            align_items: AlignItems::Normal,
            align_self: AlignSelf::Auto,
            align_content: AlignContent::Normal,
            row_gap: Gap::Normal,
            column_gap: Gap::Normal,
            order: 0,
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            scrollbar_width: ScrollbarWidth::Auto,
            visibility: Visibility::Visible,
            pointer_events: PointerEvents::Auto,
            cursor: Cursor::Auto,
            accent_color: None,
            caret_color: None,
            color: Color::BLACK,
            background_color: Color::TRANSPARENT,
            image_rendering: ImageRendering::Auto,
            font_family: match PropertyId::FontFamily.initial() {
                Some(PropertyValue::FontFamily(family)) => family,
                _ => FontFamily(Arc::new([])),
            },
            lang: None,
            font_size: MEDIUM_FONT_SIZE,
            font_weight: 400.0,
            font_style: FontStyle::Normal,
            font_stretch: 100.0,
            line_height: LineHeight::Normal,
            letter_spacing: 0.0,
            word_spacing: 0.0,
            text_align: TextAlign::Start,
            text_decoration_line: TextDecorationLine::NONE,
            white_space: WhiteSpace::Normal,
            vertical_align: VerticalAlign::Baseline,
            rare: Rare(Arc::new(RareStyle::initial())),
            custom: Arc::default(),
            current_color: 0,
            was_inline: true,
            inherits_transform: false,
        });
        &INITIAL
    }

    /// Gives the borders their initial values for this element: the width
    /// `medium` and the element's `color`.
    ///
    /// Call it once `color` is set and before the other declarations are.
    pub(in crate::style) fn initial_borders(&mut self) {
        self.reset_border_colors();
        self.border_top_width = MEDIUM_BORDER;
        self.border_right_width = MEDIUM_BORDER;
        self.border_bottom_width = MEDIUM_BORDER;
        self.border_left_width = MEDIUM_BORDER;
    }
}
