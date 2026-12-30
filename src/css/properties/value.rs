//! The value of a longhand property.

use std::sync::Arc;

use smol_str::SmolStr;

use crate::{
    ImageBase, Location,
    css::{
        motion::{
            Direction, Easing, FillMode, Iterations, PlayState, ScrollBehavior, TransitionBehavior,
            TransitionProperty,
        },
        values::{
            AlignContent, AlignItems, AlignSelf, Appearance, BackgroundRepeat, BackgroundSize,
            BorderImageOutset, BorderImageRepeat, BorderImageSlice, BorderImageWidth, BorderStyle,
            BoxArea, BoxSizing, Color, ColorStop, Content, CornerRadius, Cursor, Display,
            FlexDirection, FlexWrap, FontFamily, FontSize, FontStretch, FontStyle, FontWeight, Gap,
            Image, ImageRendering, JustifyContent, Layers, LengthPercentage, LengthPercentageAuto,
            LengthPercentageNone, LineHeight, Number, ObjectFit, Overflow, PointerEvents, Position,
            Position2, RelativeFontWeight, ScrollbarWidth, Shadows, Spacing, TextAlign,
            TextDecorationLine, TransformFunction, VerticalAlign, Visibility, WhiteSpace, ZIndex,
        },
    },
};

/// A declared value of a longhand property.
#[derive(Clone, PartialEq, Debug)]
pub enum PropertyValue {
    /// A [`Display`].
    Display(Display),
    /// A [`Position`].
    Position(Position),
    /// A [`BoxSizing`].
    BoxSizing(BoxSizing),
    /// A [`FlexDirection`].
    FlexDirection(FlexDirection),
    /// A [`FlexWrap`].
    FlexWrap(FlexWrap),
    /// A [`JustifyContent`].
    JustifyContent(JustifyContent),
    /// An [`AlignItems`].
    AlignItems(AlignItems),
    /// An [`AlignSelf`].
    AlignSelf(AlignSelf),
    /// An [`AlignContent`].
    AlignContent(AlignContent),
    /// An [`Overflow`].
    Overflow(Overflow),
    /// A [`Visibility`].
    Visibility(Visibility),
    /// A [`ScrollbarWidth`].
    ScrollbarWidth(ScrollbarWidth),
    /// A [`PointerEvents`].
    PointerEvents(PointerEvents),
    /// An [`Appearance`].
    Appearance(Appearance),
    /// `accent-color`: a color, or `None` for `auto`.
    AccentColor(Option<Color>),
    /// `caret-color`: a color, or `None` for `auto`.
    CaretColor(Option<Color>),
    /// A [`Cursor`].
    Cursor(Cursor),
    /// A [`FontStyle`].
    FontStyle(FontStyle),
    /// A [`TextAlign`].
    TextAlign(TextAlign),
    /// A [`WhiteSpace`].
    WhiteSpace(WhiteSpace),
    /// A [`VerticalAlign`].
    VerticalAlign(VerticalAlign),
    /// A [`BorderStyle`].
    BorderStyle(BorderStyle),
    /// A [`TextDecorationLine`].
    TextDecorationLine(TextDecorationLine),
    /// A [`LengthPercentage`].
    LengthPercentage(LengthPercentage),
    /// A [`LengthPercentageAuto`].
    LengthPercentageAuto(LengthPercentageAuto),
    /// A [`LengthPercentageNone`].
    LengthPercentageNone(LengthPercentageNone),
    /// A [`Color`].
    Color(Color),
    /// A [`Number`].
    Number(Number),
    /// An integer (`order`).
    Integer(i32),
    /// A [`FontFamily`].
    FontFamily(FontFamily),
    /// A [`FontWeight`].
    FontWeight(FontWeight),
    /// `font-weight: bolder` or `lighter`, which computes to a
    /// [`FontWeight`].
    RelativeFontWeight(RelativeFontWeight),
    /// A [`FontStretch`].
    FontStretch(FontStretch),
    /// A [`FontSize`].
    FontSize(FontSize),
    /// A [`LineHeight`].
    LineHeight(LineHeight),
    /// A [`ZIndex`].
    ZIndex(ZIndex),
    /// A [`CornerRadius`].
    CornerRadius(CornerRadius),
    /// A [`Gap`].
    Gap(Gap),
    /// A [`Spacing`].
    Spacing(Spacing),
    /// An [`ImageRendering`].
    ImageRendering(ImageRendering),
    /// An [`ObjectFit`].
    ObjectFit(ObjectFit),
    /// A [`Position2`].
    Position2(Position2),
    /// A [`Content`].
    Content(Content),
    /// The [`Image`] of each background layer.
    Images(Layers<Image>),
    /// The position of each background layer along an axis.
    Positions(Layers<LengthPercentage>),
    /// The [`BackgroundSize`] of each background layer.
    BackgroundSizes(Layers<BackgroundSize>),
    /// The [`BackgroundRepeat`] of each background layer.
    BackgroundRepeats(Layers<BackgroundRepeat>),
    /// The [`BoxArea`] of each background layer.
    BoxAreas(Layers<BoxArea>),
    /// An [`Image`].
    Image(Image),
    /// A [`BorderImageSlice`].
    BorderImageSlice(BorderImageSlice),
    /// The [`BorderImageWidth`] of the top, right, bottom and left.
    BorderImageWidths(Arc<[BorderImageWidth; 4]>),
    /// The [`BorderImageOutset`] of the top, right, bottom and left.
    BorderImageOutsets(Arc<[BorderImageOutset; 4]>),
    /// A [`BorderImageRepeat`].
    BorderImageRepeat(BorderImageRepeat),
    /// The shadows of a box.
    Shadows(Shadows),
    /// The functions of `transform`. The list is empty for `none`.
    Transform(Arc<[TransformFunction]>),
    /// The computed value of a custom property: its tokens, or nothing if the
    /// property has no value. No longhand parses to this.
    Custom(Arc<str>),
    /// A list of times in seconds: durations or delays.
    Times(Arc<[f32]>),
    /// A list of [`Easing`]s.
    Easings(Arc<[Easing]>),
    /// The entries of `transition-property`.
    TransitionProperties(Arc<[TransitionProperty]>),
    /// A list of [`TransitionBehavior`]s.
    TransitionBehaviors(Arc<[TransitionBehavior]>),
    /// The entries of `animation-name`, `None` for `none`.
    AnimationNames(Arc<[Option<SmolStr>]>),
    /// A list of [`Iterations`].
    Iterations(Arc<[Iterations]>),
    /// A list of [`Direction`]s.
    Directions(Arc<[Direction]>),
    /// A list of [`FillMode`]s.
    FillModes(Arc<[FillMode]>),
    /// A list of [`PlayState`]s.
    PlayStates(Arc<[PlayState]>),
    /// A [`ScrollBehavior`].
    ScrollBehavior(ScrollBehavior),
}

// A stylesheet holds one value per longhand that a declaration sets.
const _: () = assert!(size_of::<PropertyValue>() <= 40);

impl PropertyValue {
    /// Whether it names image files.
    pub(crate) fn names_files(&self) -> bool {
        match self {
            PropertyValue::Images(layers) => layers.iter().any(|image| image.file().is_some()),
            PropertyValue::Image(image) => image.file().is_some(),
            _ => false,
        }
    }

    /// Replaces the base and the location of the image files it names by those
    /// given.
    pub(crate) fn name_files(&mut self, base: Option<&ImageBase>, location: Option<Location>) {
        if !self.names_files() {
            return;
        }
        match self {
            PropertyValue::Images(layers) => {
                *layers = layers.map(|image| image.named(base, location));
            }
            PropertyValue::Image(image) => *image = image.named(base, location),
            _ => {}
        }
    }

    /// How many steps of a styling pass computing the value takes, on top of
    /// the one for its declaration.
    ///
    /// This is one step per byte of the color stops of gradients, and of a
    /// list of more than one background layer, shadow or transform function.
    pub(crate) fn steps(&self) -> usize {
        fn list_bytes<T>(list: &[T]) -> usize {
            if list.len() > 1 { size_of_val(list) } else { 0 }
        }
        let stop_bytes = |image: &Image| image.stops() * size_of::<ColorStop>();
        match self {
            PropertyValue::Images(layers) => {
                list_bytes(layers) + layers.iter().map(stop_bytes).sum::<usize>()
            }
            PropertyValue::Image(image) => stop_bytes(image),
            PropertyValue::Shadows(shadows) => list_bytes(shadows),
            PropertyValue::Positions(layers) => list_bytes(layers),
            PropertyValue::BackgroundSizes(layers) => list_bytes(layers),
            PropertyValue::BackgroundRepeats(layers) => list_bytes(layers),
            PropertyValue::BoxAreas(layers) => list_bytes(layers),
            PropertyValue::Transform(functions) => list_bytes(functions),
            _ => 0,
        }
    }
}
