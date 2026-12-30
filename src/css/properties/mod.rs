//! The supported longhand properties and their values.
//!
//! [`longhands!`] below is the central table: one line per longhand gives its
//! name, whether it inherits, its value parser and its initial value. To add a
//! longhand, add a line here, a parser in `parse`, and, for a new type of
//! value, a variant of [`PropertyValue`] with its text in `serialize`.

mod parse;
mod serialize;
#[cfg(test)]
mod tests;
mod unsupported;
mod value;

use std::sync::Arc;

use cssparser::Parser;
use smol_str::SmolStr;

pub(super) use parse::{border, layout, paint, text};
pub(super) use unsupported::unsupported;
pub use value::PropertyValue;

// Keeps the lines of the table short.
use PropertyValue as V;

use super::{
    motion::{
        Direction, Easing, FillMode, Iterations, PlayState, ScrollBehavior, TransitionBehavior,
        TransitionProperty,
    },
    parsing::Fail,
    values::{
        AbsoluteSize, AlignContent, AlignItems, AlignSelf, Appearance, BackgroundRepeat,
        BackgroundSize, BorderImageOutset, BorderImageRepeat, BorderImageSlice, BorderImageWidth,
        BorderStyle, BoxArea, BoxSizing, Color, Content, CornerRadius, Cursor, Display, FamilyName,
        FlexDirection, FlexWrap, FontFamily, FontSize, FontStretch, FontStyle, FontWeight, Gap,
        GenericFamily, Image, ImageRendering, JustifyContent, LengthPercentage,
        LengthPercentageAuto, LengthPercentageNone, LineHeight, ObjectFit, Overflow, PointerEvents,
        Position, Position2, ScrollbarWidth, Spacing, TextAlign, TextDecorationLine, VerticalAlign,
        Visibility, WhiteSpace, ZIndex,
    },
};
use parse::motion;

/// A value parser. It may leave some of the input over, which the caller
/// checks.
pub(super) type ParseFn = fn(&mut Parser) -> Result<PropertyValue, Fail>;

/// Declares [`PropertyId`] from the table of longhands.
macro_rules! longhands {
    ($($variant:ident $name:literal, $inherited:literal, $parse:path, $initial:expr;)+) => {
        /// A property: one variant per supported longhand, plus custom
        /// properties (`--name`).
        #[derive(Clone, PartialEq, Eq, Hash, Debug)]
        pub enum PropertyId {
            $(#[doc = concat!("`", $name, "`")] $variant,)+
            /// A custom property, named with its leading `--`.
            Custom(SmolStr),
        }

        impl PropertyId {
            /// Every longhand, in the table's order.
            pub const LONGHANDS: &[PropertyId] = &[$(PropertyId::$variant),+];

            /// The name as CSS writes it.
            pub fn name(&self) -> &str {
                match self {
                    $(Self::$variant => $name,)+
                    Self::Custom(name) => name,
                }
            }

            /// The property with this name, ignoring ASCII case. The names of
            /// custom properties are case-sensitive and kept as written.
            pub fn from_name(name: &str) -> Option<PropertyId> {
                if name.starts_with("--") && name.len() > 2 {
                    return Some(Self::Custom(name.into()));
                }
                $(if name.eq_ignore_ascii_case($name) {
                    return Some(Self::$variant);
                })+
                // Chromium's alias, which computes as the standard name.
                if name.eq_ignore_ascii_case("-webkit-appearance") {
                    return Some(Self::Appearance);
                }
                None
            }

            /// Whether the property inherits by default.
            pub fn inherited(&self) -> bool {
                match self {
                    $(Self::$variant => $inherited,)+
                    Self::Custom(_) => true,
                }
            }

            /// The initial value. Custom properties have none.
            pub fn initial(&self) -> Option<PropertyValue> {
                Some(match self {
                    $(Self::$variant => $initial,)+
                    Self::Custom(_) => return None,
                })
            }

            /// The parser of the property's values. Custom properties have none.
            pub(crate) fn parser(&self) -> Option<ParseFn> {
                match self {
                    $(Self::$variant => Some($parse),)+
                    Self::Custom(_) => None,
                }
            }

            /// The longhand's position in [`LONGHANDS`](Self::LONGHANDS).
            pub(crate) fn index(&self) -> Option<usize> {
                #[allow(dead_code, reason = "only the discriminants are used")]
                enum Slot { $($variant,)+ }
                match self {
                    $(Self::$variant => Some(Slot::$variant as usize),)+
                    Self::Custom(_) => None,
                }
            }
        }
    };
}

// Initial values that several longhands have.
const AUTO: V = V::LengthPercentageAuto(LengthPercentageAuto::Auto);
const ZERO: V = V::LengthPercentage(LengthPercentage::ZERO);
const ZERO_MARGIN: V = V::LengthPercentageAuto(LengthPercentageAuto::LengthPercentage(
    LengthPercentage::ZERO,
));
const NO_MAXIMUM: V = V::LengthPercentageNone(LengthPercentageNone::None);
/// `medium`.
const BORDER_WIDTH: V = V::LengthPercentage(LengthPercentage::px(3.0));
const NO_BORDER: V = V::BorderStyle(BorderStyle::None);
const CURRENT_COLOR: V = V::Color(Color::CurrentColor);
const SQUARE: V = V::CornerRadius(CornerRadius::SQUARE);
const CENTER: V = V::Position2(Position2::CENTER);

// The variant, the name, whether it inherits, the parser, the initial value.
longhands! {
    Display "display", false, layout::display, V::Display(Display::Inline);
    BoxSizing "box-sizing", false, layout::box_sizing, V::BoxSizing(BoxSizing::ContentBox);
    Width "width", false, layout::size, AUTO;
    Height "height", false, layout::size, AUTO;
    MinWidth "min-width", false, layout::size, AUTO;
    MinHeight "min-height", false, layout::size, AUTO;
    MaxWidth "max-width", false, layout::max_size, NO_MAXIMUM;
    MaxHeight "max-height", false, layout::max_size, NO_MAXIMUM;
    MarginTop "margin-top", false, layout::length_auto, ZERO_MARGIN;
    MarginRight "margin-right", false, layout::length_auto, ZERO_MARGIN;
    MarginBottom "margin-bottom", false, layout::length_auto, ZERO_MARGIN;
    MarginLeft "margin-left", false, layout::length_auto, ZERO_MARGIN;
    PaddingTop "padding-top", false, layout::padding, ZERO;
    PaddingRight "padding-right", false, layout::padding, ZERO;
    PaddingBottom "padding-bottom", false, layout::padding, ZERO;
    PaddingLeft "padding-left", false, layout::padding, ZERO;
    BorderTopWidth "border-top-width", false, border::line_width, BORDER_WIDTH;
    BorderRightWidth "border-right-width", false, border::line_width, BORDER_WIDTH;
    BorderBottomWidth "border-bottom-width", false, border::line_width, BORDER_WIDTH;
    BorderLeftWidth "border-left-width", false, border::line_width, BORDER_WIDTH;
    BorderTopStyle "border-top-style", false, border::border_style, NO_BORDER;
    BorderRightStyle "border-right-style", false, border::border_style, NO_BORDER;
    BorderBottomStyle "border-bottom-style", false, border::border_style, NO_BORDER;
    BorderLeftStyle "border-left-style", false, border::border_style, NO_BORDER;
    BorderTopColor "border-top-color", false, paint::color, CURRENT_COLOR;
    BorderRightColor "border-right-color", false, paint::color, CURRENT_COLOR;
    BorderBottomColor "border-bottom-color", false, paint::color, CURRENT_COLOR;
    BorderLeftColor "border-left-color", false, paint::color, CURRENT_COLOR;
    BorderTopLeftRadius "border-top-left-radius", false, border::corner_radius, SQUARE;
    BorderTopRightRadius "border-top-right-radius", false, border::corner_radius, SQUARE;
    BorderBottomRightRadius "border-bottom-right-radius", false, border::corner_radius, SQUARE;
    BorderBottomLeftRadius "border-bottom-left-radius", false, border::corner_radius, SQUARE;
    Position "position", false, layout::position, V::Position(Position::Static);
    Top "top", false, layout::length_auto, AUTO;
    Right "right", false, layout::length_auto, AUTO;
    Bottom "bottom", false, layout::length_auto, AUTO;
    Left "left", false, layout::length_auto, AUTO;
    ZIndex "z-index", false, layout::z_index, V::ZIndex(ZIndex::Auto);
    FlexDirection "flex-direction", false, layout::flex_direction, V::FlexDirection(FlexDirection::Row);
    FlexWrap "flex-wrap", false, layout::flex_wrap, V::FlexWrap(FlexWrap::Nowrap);
    FlexGrow "flex-grow", false, layout::flex_factor, V::Number(0.0);
    FlexShrink "flex-shrink", false, layout::flex_factor, V::Number(1.0);
    FlexBasis "flex-basis", false, layout::flex_basis, AUTO;
    JustifyContent "justify-content", false, layout::justify_content,
        V::JustifyContent(JustifyContent::Normal);
    AlignItems "align-items", false, layout::align_items, V::AlignItems(AlignItems::Normal);
    AlignSelf "align-self", false, layout::align_self, V::AlignSelf(AlignSelf::Auto);
    AlignContent "align-content", false, layout::align_content, V::AlignContent(AlignContent::Normal);
    RowGap "row-gap", false, layout::gap, V::Gap(Gap::Normal);
    ColumnGap "column-gap", false, layout::gap, V::Gap(Gap::Normal);
    Order "order", false, layout::integer, V::Integer(0);
    OverflowX "overflow-x", false, layout::overflow, V::Overflow(Overflow::Visible);
    OverflowY "overflow-y", false, layout::overflow, V::Overflow(Overflow::Visible);
    ScrollbarWidth "scrollbar-width", false, layout::scrollbar_width, V::ScrollbarWidth(ScrollbarWidth::Auto);
    Visibility "visibility", true, layout::visibility, V::Visibility(Visibility::Visible);
    PointerEvents "pointer-events", true, paint::pointer_events, V::PointerEvents(PointerEvents::Auto);
    Cursor "cursor", true, paint::cursor, V::Cursor(Cursor::Auto);
    Appearance "appearance", false, paint::appearance, V::Appearance(Appearance::None);
    AccentColor "accent-color", true, paint::accent_color, V::AccentColor(None);
    CaretColor "caret-color", true, paint::caret_color, V::CaretColor(None);
    Color "color", true, paint::color, V::Color(Color::BLACK);
    BackgroundColor "background-color", false, paint::color, V::Color(Color::TRANSPARENT);
    BackgroundImage "background-image", false, paint::background_image, V::Images(Image::None.into());
    BackgroundPositionX "background-position-x", false, paint::background_position_x,
        V::Positions(LengthPercentage::ZERO_PERCENT.into());
    BackgroundPositionY "background-position-y", false, paint::background_position_y,
        V::Positions(LengthPercentage::ZERO_PERCENT.into());
    BackgroundSize "background-size", false, paint::background_size,
        V::BackgroundSizes(BackgroundSize::AUTO.into());
    BackgroundRepeat "background-repeat", false, paint::background_repeat,
        V::BackgroundRepeats(BackgroundRepeat::REPEAT.into());
    BackgroundOrigin "background-origin", false, paint::background_origin,
        V::BoxAreas(BoxArea::PaddingBox.into());
    BackgroundClip "background-clip", false, paint::background_clip,
        V::BoxAreas(BoxArea::BorderBox.into());
    BorderImageSource "border-image-source", false, border::border_image_source, V::Image(Image::None);
    BorderImageSlice "border-image-slice", false, border::border_image_slice,
        V::BorderImageSlice(BorderImageSlice::INITIAL);
    BorderImageWidth "border-image-width", false, border::border_image_width,
        V::BorderImageWidths(Arc::new(BorderImageWidth::INITIAL));
    BorderImageOutset "border-image-outset", false, border::border_image_outset,
        V::BorderImageOutsets(Arc::new(BorderImageOutset::INITIAL));
    BorderImageRepeat "border-image-repeat", false, border::border_image_repeat,
        V::BorderImageRepeat(BorderImageRepeat::INITIAL);
    BoxShadow "box-shadow", false, paint::box_shadow, V::Shadows(Arc::new([]));
    ImageRendering "image-rendering", true, paint::image_rendering,
        V::ImageRendering(ImageRendering::Auto);
    ObjectFit "object-fit", false, paint::object_fit, V::ObjectFit(ObjectFit::Fill);
    ObjectPosition "object-position", false, paint::object_position, CENTER;
    Content "content", false, text::content, V::Content(Content::Normal);
    Transform "transform", false, paint::transform, V::Transform(Arc::new([]));
    TransformOrigin "transform-origin", false, paint::transform_origin, CENTER;
    Opacity "opacity", false, paint::opacity, V::Number(1.0);
    FontFamily "font-family", true, text::font_family,
        V::FontFamily(FontFamily(Arc::new([FamilyName::Generic(GenericFamily::Serif)])));
    FontSize "font-size", true, text::font_size, V::FontSize(FontSize::Keyword(AbsoluteSize::Medium));
    FontWeight "font-weight", true, text::font_weight, V::FontWeight(FontWeight(400.0));
    FontStyle "font-style", true, text::font_style, V::FontStyle(FontStyle::Normal);
    FontStretch "font-stretch", true, text::font_stretch, V::FontStretch(FontStretch(100.0));
    LineHeight "line-height", true, text::line_height, V::LineHeight(LineHeight::Normal);
    LetterSpacing "letter-spacing", true, text::spacing, V::Spacing(Spacing::Normal);
    WordSpacing "word-spacing", true, text::spacing, V::Spacing(Spacing::Normal);
    TextAlign "text-align", true, text::text_align, V::TextAlign(TextAlign::Start);
    TextDecorationLine "text-decoration-line", false, text::text_decoration_line,
        V::TextDecorationLine(TextDecorationLine::NONE);
    WhiteSpace "white-space", true, text::white_space, V::WhiteSpace(WhiteSpace::Normal);
    VerticalAlign "vertical-align", false, layout::vertical_align,
        V::VerticalAlign(VerticalAlign::Baseline);
    TransitionProperty "transition-property", false, motion::transition_property,
        V::TransitionProperties(Arc::new([TransitionProperty::All]));
    TransitionDuration "transition-duration", false, motion::transition_duration, V::Times(Arc::new([0.0]));
    TransitionTimingFunction "transition-timing-function", false, motion::easings,
        V::Easings(Arc::new([Easing::Ease]));
    TransitionDelay "transition-delay", false, motion::delays, V::Times(Arc::new([0.0]));
    TransitionBehavior "transition-behavior", false, motion::transition_behavior,
        V::TransitionBehaviors(Arc::new([TransitionBehavior::Normal]));
    AnimationName "animation-name", false, motion::animation_name, V::AnimationNames(Arc::new([None]));
    AnimationDuration "animation-duration", false, motion::animation_duration, V::Times(Arc::new([0.0]));
    AnimationTimingFunction "animation-timing-function", false, motion::easings,
        V::Easings(Arc::new([Easing::Ease]));
    AnimationDelay "animation-delay", false, motion::delays, V::Times(Arc::new([0.0]));
    AnimationIterationCount "animation-iteration-count", false, motion::animation_iteration_count,
        V::Iterations(Arc::new([Iterations::Count(1.0)]));
    AnimationDirection "animation-direction", false, motion::animation_direction,
        V::Directions(Arc::new([Direction::Normal]));
    AnimationFillMode "animation-fill-mode", false, motion::animation_fill_mode,
        V::FillModes(Arc::new([FillMode::None]));
    AnimationPlayState "animation-play-state", false, motion::animation_play_state,
        V::PlayStates(Arc::new([PlayState::Running]));
    ScrollBehavior "scroll-behavior", false, layout::scroll_behavior,
        V::ScrollBehavior(ScrollBehavior::Auto);
}
