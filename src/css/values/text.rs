//! Fonts, text and generated content.

use std::sync::Arc;

use cssparser::{serialize_identifier, serialize_string};
use smol_str::SmolStr;

use super::{keywords::keywords, length::LengthPercentage};
use crate::css::parsing::reserved_name;

/// `font-family`: names and generic families in order of preference.
#[derive(Clone, PartialEq, Debug)]
pub struct FontFamily(pub Arc<[FamilyName]>);

/// One entry of a [`FontFamily`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FamilyName {
    /// A family by its name.
    Named(SmolStr),
    /// A generic family, such as `serif`.
    Generic(GenericFamily),
}

impl FamilyName {
    /// Writes the family as Chromium does. A name is quoted, unless it is a
    /// single identifier that is not a keyword and does not start with `--`.
    pub(crate) fn write_css(&self, out: &mut String) {
        let name = match self {
            FamilyName::Generic(generic) => return out.push_str(generic.as_str()),
            FamilyName::Named(name) => name,
        };
        let mut ident = String::new();
        let bare = serialize_identifier(name, &mut ident).is_ok()
            && ident == name.as_str()
            && !name.is_empty()
            && !name.starts_with("--")
            && GenericFamily::from_ident(name).is_err()
            && !reserved_name(name);
        if bare {
            out.push_str(name);
        } else {
            let _ = serialize_string(name, out);
        }
    }
}

keywords!(
    /// The generic font families.
    GenericFamily {
        Serif = "serif",
        SansSerif = "sans-serif",
        Monospace = "monospace",
        Cursive = "cursive",
        Fantasy = "fantasy",
        SystemUi = "system-ui",
        Math = "math",
    }
);

/// `font-size`.
#[derive(Clone, PartialEq, Debug)]
pub enum FontSize {
    /// `medium` and the other absolute sizes.
    Keyword(AbsoluteSize),
    /// `larger`: 1.2 times the parent's.
    Larger,
    /// `smaller`: the parent's divided by 1.2.
    Smaller,
    /// A length, or a percentage of the parent's size.
    LengthPercentage(LengthPercentage),
}

keywords!(
    /// The keywords of `font-size` that name a size.
    AbsoluteSize {
        XxSmall = "xx-small",
        XSmall = "x-small",
        Small = "small",
        Medium = "medium",
        Large = "large",
        XLarge = "x-large",
        XxLarge = "xx-large",
        XxxLarge = "xxx-large",
    }
    unsupported ["math"]
);

/// `font-weight` as a number from 1 to 1000: `normal` is 400, `bold` 700.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FontWeight(pub f32);

keywords!(
    /// The keywords of `font-weight` that depend on the parent's weight.
    RelativeFontWeight {
        Bolder = "bolder",
        Lighter = "lighter",
    }
);

/// `font-stretch` as a percentage of the normal width: `condensed` is 75.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FontStretch(pub f32);

keywords!(
    /// `font-style`.
    FontStyle {
        Normal = "normal",
        Italic = "italic",
        Oblique = "oblique",
    }
);

/// `line-height`.
#[derive(Clone, PartialEq, Debug)]
pub enum LineHeight {
    /// `normal`: from the font's metrics.
    Normal,
    /// Times the element's font size, inherited as the number.
    Number(f32),
    /// A length, or a percentage of the font size.
    Length(LengthPercentage),
}

/// `letter-spacing` and `word-spacing`: `normal` or a length (never a
/// percentage).
#[derive(Clone, PartialEq, Debug)]
pub enum Spacing {
    /// `normal`: the font's own spacing.
    Normal,
    /// Added to the font's spacing.
    Length(LengthPercentage),
}

keywords!(
    /// `text-align`.
    TextAlign {
        Start = "start",
        End = "end",
        Left = "left",
        Right = "right",
        Center = "center",
        Justify = "justify",
    }
    unsupported ["match-parent", "justify-all", "-webkit-left", "-webkit-right", "-webkit-center"]
);

keywords!(
    /// `white-space`.
    WhiteSpace {
        Normal = "normal",
        Nowrap = "nowrap",
        Pre = "pre",
        PreWrap = "pre-wrap",
        PreLine = "pre-line",
    }
    unsupported ["break-spaces"]
);

/// `text-decoration-line`: the set of lines drawn.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct TextDecorationLine {
    /// `underline`.
    pub underline: bool,
    /// `line-through`.
    pub line_through: bool,
}

impl TextDecorationLine {
    /// No line.
    pub const NONE: TextDecorationLine = TextDecorationLine {
        underline: false,
        line_through: false,
    };

    pub(crate) fn as_str(self) -> &'static str {
        match (self.underline, self.line_through) {
            (false, false) => "none",
            (true, false) => "underline",
            (false, true) => "line-through",
            (true, true) => "underline line-through",
        }
    }
}

/// `content`: what a pseudo-element generates.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Content {
    /// `normal`, which generates nothing.
    Normal,
    /// `none`: nothing.
    None,
    /// A text: the strings of the value, joined.
    Text(Arc<str>),
}

impl Content {
    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            Content::Normal => out.push_str("normal"),
            Content::None => out.push_str("none"),
            Content::Text(text) => {
                let _ = serialize_string(text, out);
            }
        }
    }
}
