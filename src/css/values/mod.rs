//! The typed values of declarations: lengths, colors, numbers and the
//! keywords of every supported property.
//!
//! Each file holds the types of one kind of value, and how they are parsed
//! and written.

// Values that many properties share.
mod calc;
mod color;
mod keywords;
mod length;
mod number;
mod position;

// Values of one group of properties.
mod animation;
mod background;
mod border;
mod border_image;
mod gradient;
mod image;
mod layout;
mod shadow;
mod text;
mod transform;
mod user_interface;

#[cfg(test)]
mod tests;

pub use {
    animation::{Direction, FillMode, PlayState, TransitionBehavior},
    background::{BackgroundRepeat, BackgroundSize, BoxArea, Layers, RepeatStyle},
    border::{BorderStyle, CornerRadius},
    border_image::{
        BorderImageFill, BorderImageOutset, BorderImageRepeat, BorderImageSlice, BorderImageWidth,
        Slice,
    },
    calc::CalcNode,
    color::Color,
    gradient::{ColorStop, Gradient, GradientLine, RadialExtent, RadialShape},
    image::{Image, ImageRendering, ObjectFit},
    layout::{
        AlignContent, AlignItems, AlignSelf, BoxSizing, Display, FlexDirection, FlexWrap, Gap,
        JustifyContent, Overflow, Position, ScrollBehavior, ScrollbarWidth, VerticalAlign,
        Visibility, ZIndex,
    },
    length::{Length, LengthPercentage, LengthPercentageAuto, LengthPercentageNone},
    number::Number,
    position::Position2,
    shadow::{Shadow, Shadows},
    text::{
        AbsoluteSize, Content, FamilyName, FontFamily, FontSize, FontStretch, FontStyle,
        FontWeight, GenericFamily, LineHeight, RelativeFontWeight, Spacing, TextAlign,
        TextDecorationLine, WhiteSpace,
    },
    transform::TransformFunction,
    user_interface::{Appearance, Cursor, PointerEvents},
};

// What the parsers of the properties take from here.
pub(super) use {
    background::{parse_background_repeat, parse_background_size, parse_layers},
    border_image::{
        parse_border_image_outset, parse_border_image_repeat, parse_border_image_slice,
        parse_border_image_width,
    },
    color::parse_color,
    image::parse_image,
    length::{Accept, parse_length_percentage, parse_length_percentage_auto},
    number::{
        Sign, finite, parse_angle_unit, parse_comma_numbers, parse_factor, parse_number,
        parse_time, percent, refuse_math, refuse_math_but_percentages, write_number,
        write_separated,
    },
    position::{PositionSyntax, parse_position, parse_position_x, parse_position_y},
    shadow::parse_shadows,
    transform::{parse_transform, parse_transform_origin},
};
