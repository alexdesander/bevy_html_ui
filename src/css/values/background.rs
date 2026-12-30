//! How backgrounds are layered, sized and repeated.

use std::{ops::Deref, sync::Arc};

use cssparser::Parser;

use super::{
    keywords::keywords,
    length::{Accept, LengthPercentageAuto, parse_length_percentage_auto},
};
use crate::{
    css::parsing::{Fail, comma_list, keyword, optional},
    limits::MAX_BACKGROUND_LAYERS,
};

/// The values of a property that has one per background layer, the topmost
/// layer first. The list is never empty, and clones share it.
#[derive(Clone, Debug)]
pub struct Layers<T>(Arc<[T]>);

impl<T> Layers<T> {
    /// The value of layer `index`. A list with fewer values than there are
    /// layers starts over.
    pub fn layer(&self, index: usize) -> &T {
        &self.0[index % self.0.len()]
    }

    /// The list with `map` applied to each value.
    pub(crate) fn map<U>(&self, map: impl FnMut(&T) -> U) -> Layers<U> {
        Layers(self.0.iter().map(map).collect())
    }

    /// The list repeated or cut to `count` layers, which must not be zero.
    pub(crate) fn cycled(&self, count: usize) -> Self
    where
        T: Clone,
    {
        if self.0.len() == count {
            return self.clone();
        }
        Self((0..count).map(|index| self.layer(index).clone()).collect())
    }
}

impl<T> From<T> for Layers<T> {
    fn from(value: T) -> Self {
        Self(Arc::new([value]))
    }
}

impl<T> Deref for Layers<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T: PartialEq> PartialEq for Layers<T> {
    fn eq(&self, other: &Self) -> bool {
        // Most lists that are equal are the same one, shared.
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

/// Parses one to [`MAX_BACKGROUND_LAYERS`] values that `parse` takes,
/// separated by commas.
pub(crate) fn parse_layers<T>(
    input: &mut Parser,
    parse: impl Fn(&mut Parser) -> Result<T, Fail>,
) -> Result<Layers<T>, Fail> {
    let values = comma_list(input, MAX_BACKGROUND_LAYERS, "layers", parse)?;
    Ok(Layers(values.into()))
}

/// One layer of `background-size`.
#[derive(Clone, PartialEq, Debug)]
pub enum BackgroundSize {
    /// `cover`: the smallest size in the image's ratio that covers the area.
    Cover,
    /// `contain`: the largest size in the image's ratio that fits the area.
    Contain,
    /// A width and a height. An `auto` one follows from the other one or from
    /// the image.
    Size(LengthPercentageAuto, LengthPercentageAuto),
}

impl BackgroundSize {
    /// `auto`.
    pub const AUTO: BackgroundSize =
        BackgroundSize::Size(LengthPercentageAuto::Auto, LengthPercentageAuto::Auto);

    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            BackgroundSize::Cover => out.push_str("cover"),
            BackgroundSize::Contain => out.push_str("contain"),
            BackgroundSize::Size(width, height) => {
                width.write_css(out);
                if *self != BackgroundSize::AUTO {
                    out.push(' ');
                    height.write_css(out);
                }
            }
        }
    }
}

/// Parses `cover`, `contain`, or a width and optionally a height.
pub(crate) fn parse_background_size(input: &mut Parser) -> Result<BackgroundSize, Fail> {
    if keyword(input, "cover") {
        return Ok(BackgroundSize::Cover);
    }
    if keyword(input, "contain") {
        return Ok(BackgroundSize::Contain);
    }
    let side = |input: &mut Parser| parse_length_percentage_auto(input, Accept::NON_NEGATIVE, &[]);
    let width = side(input)?;
    let height = optional(input, side)?.unwrap_or(LengthPercentageAuto::Auto);
    Ok(BackgroundSize::Size(width, height))
}

keywords!(
    /// How a background image repeats along an axis.
    RepeatStyle {
        Repeat = "repeat",
        NoRepeat = "no-repeat",
        Space = "space",
        Round = "round",
    }
);

/// One layer of `background-repeat`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BackgroundRepeat {
    /// Along x.
    pub x: RepeatStyle,
    /// Along y.
    pub y: RepeatStyle,
}

impl BackgroundRepeat {
    /// `repeat`.
    pub const REPEAT: BackgroundRepeat = BackgroundRepeat {
        x: RepeatStyle::Repeat,
        y: RepeatStyle::Repeat,
    };

    pub(crate) fn write_css(self, out: &mut String) {
        use RepeatStyle::{NoRepeat, Repeat};
        match (self.x, self.y) {
            (Repeat, NoRepeat) => out.push_str("repeat-x"),
            (NoRepeat, Repeat) => out.push_str("repeat-y"),
            (x, y) => {
                out.push_str(x.as_str());
                if x != y {
                    out.push(' ');
                    out.push_str(y.as_str());
                }
            }
        }
    }
}

/// Parses `repeat-x`, `repeat-y`, or how to repeat along x and, if it differs,
/// along y.
pub(crate) fn parse_background_repeat(input: &mut Parser) -> Result<BackgroundRepeat, Fail> {
    let ident = input.expect_ident()?;
    let (x, y) = cssparser::match_ignore_ascii_case! { ident,
        "repeat-x" => (RepeatStyle::Repeat, RepeatStyle::NoRepeat),
        "repeat-y" => (RepeatStyle::NoRepeat, RepeatStyle::Repeat),
        _ => {
            let x = RepeatStyle::from_ident(ident)?;
            (x, input.try_parse(RepeatStyle::parse).unwrap_or(x))
        }
    };
    Ok(BackgroundRepeat { x, y })
}

keywords!(
    /// A box of an element: `background-origin` and `background-clip`.
    BoxArea {
        BorderBox = "border-box",
        PaddingBox = "padding-box",
        ContentBox = "content-box",
    }
);
