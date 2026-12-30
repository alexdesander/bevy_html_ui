//! Shorthand properties: one table gives each its name, its longhands and the
//! function that expands a value into theirs.
//!
//! The larger of these functions are in the submodules, by group of
//! properties.

mod background;
mod border;
mod flex;
mod motion;
#[cfg(test)]
mod tests;
mod text;

use cssparser::Parser;

use super::{
    parsing::{Fail, four_sides, optional},
    properties::{ParseFn, PropertyId, PropertyValue, border as border_values, layout, paint},
};

/// Expands the value of a shorthand into the values of its longhands, in the
/// order of [`Shorthand::longhands`]. It may leave some of the input over,
/// which the caller checks.
pub(super) type ExpandFn = fn(&mut Parser) -> Result<Vec<PropertyValue>, Fail>;

/// Declares [`Shorthand`] from the table of shorthands.
macro_rules! shorthands {
    ($($variant:ident $name:literal [$($longhand:ident),+] $expand:expr;)+) => {
        /// A shorthand property, which sets several longhands at once.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Shorthand {
            $(#[doc = concat!("`", $name, "`")] $variant,)+
        }

        impl Shorthand {
            /// Every shorthand, in the table's order.
            pub const ALL: &[Shorthand] = &[$(Shorthand::$variant),+];

            /// The name as CSS writes it.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)+
                }
            }

            /// The shorthand with this name, ignoring ASCII case.
            pub fn from_name(name: &str) -> Option<Shorthand> {
                $(if name.eq_ignore_ascii_case($name) {
                    return Some(Self::$variant);
                })+
                None
            }

            /// The longhands it sets. Each use sets every one of them.
            pub fn longhands(self) -> &'static [PropertyId] {
                match self {
                    $(Self::$variant => const { &[$(PropertyId::$longhand),+] },)+
                }
            }

            pub(super) fn expander(self) -> ExpandFn {
                match self {
                    $(Self::$variant => $expand as ExpandFn,)+
                }
            }
        }
    };
}

shorthands! {
    Margin "margin" [MarginTop, MarginRight, MarginBottom, MarginLeft]
        |input| sides(input, layout::length_auto);
    Padding "padding" [PaddingTop, PaddingRight, PaddingBottom, PaddingLeft]
        |input| sides(input, layout::padding);
    Inset "inset" [Top, Right, Bottom, Left] |input| sides(input, layout::length_auto);
    Border "border" [
        BorderTopWidth, BorderRightWidth, BorderBottomWidth, BorderLeftWidth,
        BorderTopStyle, BorderRightStyle, BorderBottomStyle, BorderLeftStyle,
        BorderTopColor, BorderRightColor, BorderBottomColor, BorderLeftColor,
        BorderImageSource, BorderImageSlice, BorderImageWidth, BorderImageOutset,
        BorderImageRepeat
    ] border::border;
    BorderTop "border-top" [BorderTopWidth, BorderTopStyle, BorderTopColor]
        border::side;
    BorderRight "border-right" [BorderRightWidth, BorderRightStyle, BorderRightColor]
        border::side;
    BorderBottom "border-bottom" [BorderBottomWidth, BorderBottomStyle, BorderBottomColor]
        border::side;
    BorderLeft "border-left" [BorderLeftWidth, BorderLeftStyle, BorderLeftColor]
        border::side;
    BorderWidth "border-width"
        [BorderTopWidth, BorderRightWidth, BorderBottomWidth, BorderLeftWidth]
        |input| sides(input, border_values::line_width);
    BorderStyle "border-style"
        [BorderTopStyle, BorderRightStyle, BorderBottomStyle, BorderLeftStyle]
        |input| sides(input, border_values::border_style);
    BorderColor "border-color"
        [BorderTopColor, BorderRightColor, BorderBottomColor, BorderLeftColor]
        |input| sides(input, paint::color);
    BorderRadius "border-radius" [
        BorderTopLeftRadius, BorderTopRightRadius, BorderBottomRightRadius,
        BorderBottomLeftRadius
    ] border::border_radius;
    Flex "flex" [FlexGrow, FlexShrink, FlexBasis] flex::flex;
    FlexFlow "flex-flow" [FlexDirection, FlexWrap] flex::flex_flow;
    Gap "gap" [RowGap, ColumnGap] |input| one_or_two(input, layout::gap);
    Font "font" [FontStyle, FontWeight, FontStretch, FontSize, LineHeight, FontFamily] text::font;
    Overflow "overflow" [OverflowX, OverflowY] |input| one_or_two(input, layout::overflow);
    TextDecoration "text-decoration" [TextDecorationLine] text::text_decoration;
    BackgroundPosition "background-position" [BackgroundPositionX, BackgroundPositionY]
        background::background_position;
    BorderImage "border-image" [
        BorderImageSource, BorderImageSlice, BorderImageWidth, BorderImageOutset,
        BorderImageRepeat
    ] border::border_image;
    Background "background" [
        BackgroundColor, BackgroundImage, BackgroundPositionX, BackgroundPositionY,
        BackgroundSize, BackgroundRepeat, BackgroundOrigin, BackgroundClip
    ] background::background;
    Transition "transition" [
        TransitionProperty, TransitionDuration, TransitionTimingFunction, TransitionDelay,
        TransitionBehavior
    ] motion::transition;
    Animation "animation" [
        AnimationName, AnimationDuration, AnimationTimingFunction, AnimationDelay,
        AnimationIterationCount, AnimationDirection, AnimationFillMode, AnimationPlayState
    ] motion::animation;
}

/// The initial value of a longhand.
fn initial(property: PropertyId) -> PropertyValue {
    property
        .initial()
        .expect("every longhand has an initial value")
}

/// One to four values for the four sides.
fn sides(input: &mut Parser, parse: ParseFn) -> Result<Vec<PropertyValue>, Fail> {
    four_sides(input, parse).map(Vec::from)
}

/// Two values, of which the second defaults to the first.
fn one_or_two(input: &mut Parser, parse: ParseFn) -> Result<Vec<PropertyValue>, Fail> {
    let first = parse(input)?;
    let second = optional(input, parse)?.unwrap_or_else(|| first.clone());
    Ok(vec![first, second])
}

/// Fills an empty `slot` with a value that `parse` takes, and returns whether
/// it did.
///
/// Parts that may come in any order, each at most once, are parsed by a loop
/// that calls this for one slot after the other until none takes anything.
fn fill<T>(
    slot: &mut Option<T>,
    input: &mut Parser,
    parse: impl FnOnce(&mut Parser) -> Result<T, Fail>,
) -> Result<bool, Fail> {
    if slot.is_some() {
        return Ok(false);
    }
    *slot = optional(input, parse)?;
    Ok(slot.is_some())
}
