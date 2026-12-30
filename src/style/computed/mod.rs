//! Computed values: what the declared values of an element become once
//! relative units are resolved. Layout and paint read these.
//!
//! | File | Topic |
//! | --- | --- |
//! | this one | [`ComputedStyle`] and [`RareStyle`], one field per longhand |
//! | `initial.rs` | the initial value of every property |
//! | `inherit.rs` | what a style takes from the parent's style |
//! | `units.rs` | lengths and percentages to px |
//! | `apply.rs` | setting a property from a declared value |
//! | `current_color.rs` | which colors are `currentcolor`, and resolving them |
//! | `finish.rs` | what depends on several properties at once |
//! | `get.rs` | reading a property as `getComputedStyle` gives it |
//! | `compare.rs` | how two styles differ |
//! | `queries.rs` | questions about one style, such as what it generates |

/// Sets a field of a style's [`RareStyle`] to `$computed`, unless the field
/// already equals the declared value `$value`.
///
/// The check keeps the [`RareStyle`] shared with other styles where nothing
/// changes. It may compare a computed value with a declared one, because
/// computing a value that is already computed gives the same value.
macro_rules! set_rare {
    ($style:ident.$field:ident, $value:expr, $computed:expr) => {
        if $style.rare.$field != *$value {
            let computed = $computed;
            std::sync::Arc::make_mut(&mut $style.rare.0).$field = computed;
        }
    };
}

mod apply;
mod compare;
mod current_color;
mod finish;
mod get;
mod inherit;
mod initial;
mod queries;
mod units;

pub(super) use current_color::resolve_color;
pub(super) use units::{MEDIUM_FONT_SIZE, Units};

use std::{ops::Deref, sync::Arc};

use smol_str::SmolStr;

use super::{CustomProperties, img::Img};
use crate::{
    controls::ControlLook,
    css::{
        PropertyId,
        motion::{
            AnimationSpec, Direction, Easing, FillMode, Iterations, PlayState, ScrollBehavior,
            TransitionBehavior, TransitionProperty, TransitionSpec,
        },
        values::{
            AlignContent, AlignItems, AlignSelf, Appearance, BackgroundRepeat, BackgroundSize,
            BorderImageOutset, BorderImageRepeat, BorderImageSlice, BorderImageWidth, BorderStyle,
            BoxArea, BoxSizing, Color, Content, CornerRadius, Cursor, Display, FlexDirection,
            FlexWrap, FontFamily, FontStyle, Gap, Image, ImageRendering, JustifyContent, Layers,
            LengthPercentage, LengthPercentageAuto, LengthPercentageNone, LineHeight, ObjectFit,
            Overflow, PointerEvents, Position, Position2, ScrollbarWidth, Shadows, TextAlign,
            TextDecorationLine, TransformFunction, VerticalAlign, Visibility, WhiteSpace, ZIndex,
        },
    },
    translation::Language,
};

/// Declares [`ComputedStyle`] and [`RareStyle`] with one field per longhand,
/// and the code that must name every field.
///
/// An entry gives the variant of [`PropertyId`], the doc comment, the field
/// and its type. An entry of a rare property also gives its initial value.
macro_rules! computed_style {
    (
        $($variant:ident $name:literal $field:ident: $ty:ty;)+
        => rare:
        $($rare_variant:ident $rare_name:literal $rare:ident: $rare_ty:ty = $initial:expr;)+
    ) => {
        /// The computed values of an element's properties.
        ///
        /// Each longhand has one field, here or in [`rare`](Self::rare):
        ///
        /// - Lengths in `em`, `rem` and viewport units are resolved to px.
        /// - Percentages stay, and so does a `calc()` that holds one: it is a
        ///   [`CalcNode`](crate::css::values::CalcNode) with only
        ///   `percentage` and `px` set.
        /// - `currentcolor` is resolved, except in gradients and shadows.
        /// - The width of a border is 0 while its style is `none`.
        /// - The list of a property of background layers is as declared,
        ///   whatever the number of layers.
        #[derive(Clone, PartialEq, Debug)]
        pub struct ComputedStyle {
            $(#[doc = $name] pub $field: $ty,)+
            /// The inherited `lang` override, or the active language when unset.
            pub lang: Option<Language>,
            /// The properties that few elements set.
            pub rare: Rare,
            /// The custom properties, shared with the parent's while the
            /// element declares none.
            pub custom: Arc<CustomProperties>,
            /// Which colors computed to `currentcolor`, one bit each, as
            /// `current_color.rs` assigns them.
            ///
            /// A child that inherits such a color inherits the keyword, not
            /// the parent's color.
            current_color: u8,
            /// Whether `display` was inline-level before blockification.
            ///
            /// This decides the static position of an absolutely positioned
            /// box.
            pub(crate) was_inline: bool,
            /// Whether `transform`, `transform-origin` or `opacity` is taken
            /// from the parent.
            pub(super) inherits_transform: bool,
        }

        /// The computed values of the properties that do not inherit and that
        /// few elements set.
        #[derive(Clone, PartialEq, Debug)]
        pub struct RareStyle {
            $(#[doc = $rare_name] pub $rare: $rare_ty,)+
            /// What the attributes of an `<img>` say. Other elements have
            /// none.
            pub(super) img: Option<Img>,
            /// The transitions of the `transition-*` lists: one per entry of
            /// `transition-property` other than `none`, with the other lists
            /// repeated.
            pub transitions: Arc<[TransitionSpec]>,
            /// The animations of the `animation-*` lists: one per entry of
            /// `animation-name`, with the other lists repeated.
            pub animations: Arc<[AnimationSpec]>,
            /// What a form control shows. Other elements have none.
            pub(crate) control: Option<ControlLook>,
        }

        impl RareStyle {
            fn initial() -> Self {
                let mut rare = Self {
                    $($rare: $initial,)+
                    img: None,
                    transitions: Arc::new([]),
                    animations: Arc::new([]),
                    control: None,
                };
                rare.transitions = rare.transition_specs();
                rare.animations = rare.animation_specs();
                rare
            }

            /// Whether everything except `transform`, `transform-origin` and
            /// `opacity` equals the values of `other`.
            fn same_except_transform(&self, other: &RareStyle) -> bool {
                // Name every field, so that a new one stops this from
                // compiling.
                let RareStyle { $($rare: _,)+ img, transitions, animations, control } = self;
                $((matches!(
                    PropertyId::$rare_variant,
                    PropertyId::Transform | PropertyId::TransformOrigin | PropertyId::Opacity
                ) || self.$rare == other.$rare) &&)+
                *img == other.img
                    && *transitions == other.transitions
                    && *animations == other.animations
                    && *control == other.control
            }
        }

        impl ComputedStyle {
            /// Whether everything except [`rare`](Self::rare) equals the
            /// values of `other`.
            fn same_except_rare(&self, other: &ComputedStyle) -> bool {
                // Name every field, so that a new one stops this from
                // compiling.
                let ComputedStyle {
                    $($field: _,)+
                    lang,
                    rare: _,
                    custom,
                    current_color,
                    was_inline,
                    inherits_transform,
                } = self;
                $(self.$field == other.$field &&)+
                *lang == other.lang
                    && *custom == other.custom
                    && *current_color == other.current_color
                    && *was_inline == other.was_inline
                    && *inherits_transform == other.inherits_transform
            }

            /// Sets `property` to the value it has in `from`.
            fn copy(&mut self, from: &ComputedStyle, property: &PropertyId) {
                match property {
                    $(PropertyId::$variant => self.$field = from.$field.clone(),)+
                    $(PropertyId::$rare_variant => {
                        set_rare!(self.$rare, &from.rare.$rare, from.rare.$rare.clone())
                    })+
                    PropertyId::Custom(_) => {}
                }
            }
        }
    };
}

/// A [`RareStyle`] that styles with equal values can share. Most styles share
/// the one with the initial values.
#[derive(Clone, Debug)]
pub struct Rare(Arc<RareStyle>);

impl Deref for Rare {
    type Target = RareStyle;

    fn deref(&self) -> &RareStyle {
        &self.0
    }
}

impl PartialEq for Rare {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

computed_style! {
    Display "`display`" display: Display;
    BoxSizing "`box-sizing`" box_sizing: BoxSizing;
    Width "`width`" width: LengthPercentageAuto;
    Height "`height`" height: LengthPercentageAuto;
    MinWidth "`min-width`" min_width: LengthPercentageAuto;
    MinHeight "`min-height`" min_height: LengthPercentageAuto;
    MaxWidth "`max-width`" max_width: LengthPercentageNone;
    MaxHeight "`max-height`" max_height: LengthPercentageNone;
    MarginTop "`margin-top`" margin_top: LengthPercentageAuto;
    MarginRight "`margin-right`" margin_right: LengthPercentageAuto;
    MarginBottom "`margin-bottom`" margin_bottom: LengthPercentageAuto;
    MarginLeft "`margin-left`" margin_left: LengthPercentageAuto;
    PaddingTop "`padding-top`" padding_top: LengthPercentage;
    PaddingRight "`padding-right`" padding_right: LengthPercentage;
    PaddingBottom "`padding-bottom`" padding_bottom: LengthPercentage;
    PaddingLeft "`padding-left`" padding_left: LengthPercentage;
    BorderTopWidth "`border-top-width`, in px" border_top_width: f32;
    BorderRightWidth "`border-right-width`, in px" border_right_width: f32;
    BorderBottomWidth "`border-bottom-width`, in px" border_bottom_width: f32;
    BorderLeftWidth "`border-left-width`, in px" border_left_width: f32;
    BorderTopStyle "`border-top-style`" border_top_style: BorderStyle;
    BorderRightStyle "`border-right-style`" border_right_style: BorderStyle;
    BorderBottomStyle "`border-bottom-style`" border_bottom_style: BorderStyle;
    BorderLeftStyle "`border-left-style`" border_left_style: BorderStyle;
    BorderTopColor "`border-top-color`" border_top_color: Color;
    BorderRightColor "`border-right-color`" border_right_color: Color;
    BorderBottomColor "`border-bottom-color`" border_bottom_color: Color;
    BorderLeftColor "`border-left-color`" border_left_color: Color;
    BorderTopLeftRadius "`border-top-left-radius`" border_top_left_radius: CornerRadius;
    BorderTopRightRadius "`border-top-right-radius`" border_top_right_radius: CornerRadius;
    BorderBottomRightRadius "`border-bottom-right-radius`" border_bottom_right_radius: CornerRadius;
    BorderBottomLeftRadius "`border-bottom-left-radius`" border_bottom_left_radius: CornerRadius;
    Position "`position`" position: Position;
    Top "`top`" top: LengthPercentageAuto;
    Right "`right`" right: LengthPercentageAuto;
    Bottom "`bottom`" bottom: LengthPercentageAuto;
    Left "`left`" left: LengthPercentageAuto;
    ZIndex "`z-index`" z_index: ZIndex;
    FlexDirection "`flex-direction`" flex_direction: FlexDirection;
    FlexWrap "`flex-wrap`" flex_wrap: FlexWrap;
    FlexGrow "`flex-grow`" flex_grow: f32;
    FlexShrink "`flex-shrink`" flex_shrink: f32;
    FlexBasis "`flex-basis`" flex_basis: LengthPercentageAuto;
    JustifyContent "`justify-content`" justify_content: JustifyContent;
    AlignItems "`align-items`" align_items: AlignItems;
    AlignSelf "`align-self`" align_self: AlignSelf;
    AlignContent "`align-content`" align_content: AlignContent;
    RowGap "`row-gap`" row_gap: Gap;
    ColumnGap "`column-gap`" column_gap: Gap;
    Order "`order`" order: i32;
    OverflowX "`overflow-x`" overflow_x: Overflow;
    OverflowY "`overflow-y`" overflow_y: Overflow;
    ScrollbarWidth "`scrollbar-width`" scrollbar_width: ScrollbarWidth;
    Visibility "`visibility`" visibility: Visibility;
    PointerEvents "`pointer-events`" pointer_events: PointerEvents;
    Cursor "`cursor`" cursor: Cursor;
    AccentColor "`accent-color`: `None` for `auto`" accent_color: Option<Color>;
    CaretColor "`caret-color`: `None` for `auto` and `currentcolor`, which follow `color`" caret_color: Option<Color>;
    Color "`color`" color: Color;
    BackgroundColor "`background-color`" background_color: Color;
    ImageRendering "`image-rendering`" image_rendering: ImageRendering;
    FontFamily "`font-family`" font_family: FontFamily;
    FontSize "`font-size`, in px" font_size: f32;
    FontWeight "`font-weight`, from 1 to 1000" font_weight: f32;
    FontStyle "`font-style`" font_style: FontStyle;
    FontStretch "`font-stretch`, in percent" font_stretch: f32;
    LineHeight "`line-height`: `normal`, a number, or a length in px" line_height: LineHeight;
    LetterSpacing "`letter-spacing`, in px (`normal` is 0)" letter_spacing: f32;
    WordSpacing "`word-spacing`, in px (`normal` is 0)" word_spacing: f32;
    TextAlign "`text-align`" text_align: TextAlign;
    TextDecorationLine "`text-decoration-line`" text_decoration_line: TextDecorationLine;
    WhiteSpace "`white-space`" white_space: WhiteSpace;
    VerticalAlign "`vertical-align`" vertical_align: VerticalAlign;

    => rare:
    BackgroundImage "`background-image`" background_image: Layers<Image>
        = Image::None.into();
    BackgroundPositionX "`background-position-x`" background_position_x: Layers<LengthPercentage>
        = LengthPercentage::Percentage(0.0).into();
    BackgroundPositionY "`background-position-y`" background_position_y: Layers<LengthPercentage>
        = LengthPercentage::Percentage(0.0).into();
    BackgroundSize "`background-size`" background_size: Layers<BackgroundSize>
        = BackgroundSize::AUTO.into();
    BackgroundRepeat "`background-repeat`" background_repeat: Layers<BackgroundRepeat>
        = BackgroundRepeat::REPEAT.into();
    BackgroundOrigin "`background-origin`" background_origin: Layers<BoxArea>
        = BoxArea::PaddingBox.into();
    BackgroundClip "`background-clip`" background_clip: Layers<BoxArea>
        = BoxArea::BorderBox.into();
    BorderImageSource "`border-image-source`" border_image_source: Image = Image::None;
    BorderImageSlice "`border-image-slice`" border_image_slice: BorderImageSlice
        = BorderImageSlice::INITIAL;
    BorderImageWidth "`border-image-width`" border_image_width: [BorderImageWidth; 4]
        = BorderImageWidth::INITIAL;
    BorderImageOutset "`border-image-outset`" border_image_outset: [BorderImageOutset; 4]
        = BorderImageOutset::INITIAL;
    BorderImageRepeat "`border-image-repeat`" border_image_repeat: BorderImageRepeat
        = BorderImageRepeat::INITIAL;
    BoxShadow "`box-shadow`" box_shadow: Shadows = Arc::new([]);
    ObjectFit "`object-fit`" object_fit: ObjectFit = ObjectFit::Fill;
    ObjectPosition "`object-position`" object_position: Position2 = Position2::CENTER;
    Content "`content`" content: Content = Content::Normal;
    Transform "`transform`" transform: Arc<[TransformFunction]> = Arc::new([]);
    TransformOrigin "`transform-origin`" transform_origin: Position2 = Position2::CENTER;
    Opacity "`opacity`, from 0 to 1" opacity: f32 = 1.0;
    TransitionProperty "`transition-property`" transition_property: Arc<[TransitionProperty]>
        = Arc::new([TransitionProperty::All]);
    TransitionDuration "`transition-duration`, in seconds" transition_duration: Arc<[f32]>
        = Arc::new([0.0]);
    TransitionTimingFunction "`transition-timing-function`" transition_timing_function: Arc<[Easing]>
        = Arc::new([Easing::Ease]);
    TransitionDelay "`transition-delay`, in seconds" transition_delay: Arc<[f32]>
        = Arc::new([0.0]);
    TransitionBehavior "`transition-behavior`" transition_behavior: Arc<[TransitionBehavior]>
        = Arc::new([TransitionBehavior::Normal]);
    AnimationName "`animation-name`, none for `none`" animation_name: Arc<[Option<SmolStr>]>
        = Arc::new([None]);
    AnimationDuration "`animation-duration`, in seconds" animation_duration: Arc<[f32]>
        = Arc::new([0.0]);
    AnimationTimingFunction "`animation-timing-function`" animation_timing_function: Arc<[Easing]>
        = Arc::new([Easing::Ease]);
    AnimationDelay "`animation-delay`, in seconds" animation_delay: Arc<[f32]> = Arc::new([0.0]);
    AnimationIterationCount "`animation-iteration-count`" animation_iteration_count: Arc<[Iterations]>
        = Arc::new([Iterations::Count(1.0)]);
    AnimationDirection "`animation-direction`" animation_direction: Arc<[Direction]>
        = Arc::new([Direction::Normal]);
    AnimationFillMode "`animation-fill-mode`" animation_fill_mode: Arc<[FillMode]>
        = Arc::new([FillMode::None]);
    AnimationPlayState "`animation-play-state`" animation_play_state: Arc<[PlayState]>
        = Arc::new([PlayState::Running]);
    ScrollBehavior "`scroll-behavior`" scroll_behavior: ScrollBehavior = ScrollBehavior::Auto;
    Appearance "`appearance`" appearance: Appearance = Appearance::None;
}
