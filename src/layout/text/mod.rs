//! What inline layout hands to parley: the style of the text, the line
//! breaking rules, and the workers that shape it.
//!
//! [`ShapeKey`] names what a text was shaped from. `control_size.rs` measures
//! the text fields and selects, whose size follows from their font.

mod control_size;
mod line_break;
mod shape_key;
mod shapers;

use std::borrow::Cow;

use parley::{
    FontFamily, FontFamilyName, FontStyle, FontWeight, FontWidth, GenericFamily, LineHeight,
    TextStyle, TextWrapMode, VerticalAlign, WhiteSpaceCollapse,
};

pub(super) use control_size::{ControlSize, control_size};
pub(super) use line_break::{END_MARK, LINE_BREAK, OBJECT, START_MARK};
pub(super) use shape_key::ShapeKey;
pub(crate) use shapers::Shapers;

use super::style::layout_unit;
use crate::{
    FontEnv,
    css::values::{self, FamilyName, WhiteSpace},
    style::ComputedStyle,
    translation::LanguageFonts,
};

/// Whether parley rounds font metrics and line heights to whole pixels, as
/// Chromium does with the ascent, descent and gap of a font.
pub(super) const QUANTIZE: bool = true;

/// The largest font size that text is shaped at, in px.
const MAX_FONT_SIZE: f32 = 10_000.0;

/// The largest line height and spacing, in px. Above it, the numbers of a line
/// are not exact in `f32`.
const MAX_LENGTH: f32 = 16_777_216.0;

/// The names of all font families in `fonts`, sorted.
pub(super) fn loaded_families(fonts: &mut FontEnv) -> Vec<String> {
    let mut loaded: Vec<String> = fonts
        .fonts
        .collection
        .family_names()
        .map(str::to_owned)
        .collect();
    loaded.sort_unstable();
    loaded
}

/// The font settings that all spans of a paragraph share.
#[derive(Clone, Copy)]
pub(super) struct TextFonts<'a> {
    /// The names of all font families.
    loaded: &'a [String],
    default_family: &'a str,
    languages: &'a LanguageFonts,
}

impl<'a> TextFonts<'a> {
    pub(super) fn new(env: &FontEnv<'a>, loaded: &'a [String]) -> Self {
        Self {
            loaded,
            default_family: env.default_family,
            languages: env.languages,
        }
    }
}

/// The parley style of text of the computed style `style`, with `brush`.
///
/// The font families are, in this order: the ones that the style names, the
/// default family, those of the language, the generic ones of the style, and
/// then all loaded ones. So a text shows even if its style names no loaded
/// font. The language is that of `lang`, else the active one.
///
/// Decorations are not part of it. Paint draws them, see
/// [`InlineRun`](super::inline::InlineRun).
pub(super) fn text_style<'a>(
    style: &'a ComputedStyle,
    brush: u32,
    fonts: TextFonts<'a>,
) -> TextStyle<'a, 'static, u32> {
    let languages = fonts.languages;
    let language = style.lang.as_ref().or_else(|| languages.active());
    let language_families = language.map_or("", |id| languages.families(id));
    let font_size = font_size(style);
    let (white_space_collapse, text_wrap_mode) = match style.white_space {
        WhiteSpace::Normal => (WhiteSpaceCollapse::Collapse, TextWrapMode::Wrap),
        WhiteSpace::Nowrap => (WhiteSpaceCollapse::Collapse, TextWrapMode::NoWrap),
        WhiteSpace::Pre => (WhiteSpaceCollapse::Preserve, TextWrapMode::NoWrap),
        WhiteSpace::PreWrap => (WhiteSpaceCollapse::Preserve, TextWrapMode::Wrap),
        WhiteSpace::PreLine => (WhiteSpaceCollapse::PreserveBreaks, TextWrapMode::Wrap),
    };
    TextStyle {
        font_family: font_family(style, language_families, fonts),
        locale: language.and_then(|id| languages.locale(id).as_str().parse().ok()),
        font_size,
        font_width: FontWidth::from_percentage(bounded(style.font_stretch, 200.0).max(50.0)),
        font_style: match style.font_style {
            values::FontStyle::Normal => FontStyle::Normal,
            values::FontStyle::Italic => FontStyle::Italic,
            values::FontStyle::Oblique => FontStyle::Oblique(None),
        },
        font_weight: FontWeight::new(bounded(style.font_weight, 1000.0).max(1.0)),
        brush,
        line_height: line_height(&style.line_height, font_size),
        vertical_align: vertical_align(style.vertical_align),
        word_spacing: bounded(style.word_spacing, MAX_LENGTH),
        letter_spacing: bounded(style.letter_spacing, MAX_LENGTH),
        text_wrap_mode,
        white_space_collapse,
        ..TextStyle::default()
    }
}

/// The font families of `style` in the order [`text_style`] gives. Those of
/// the language are a CSS list.
fn font_family<'a>(
    style: &'a ComputedStyle,
    language_families: &'a str,
    fonts: TextFonts<'a>,
) -> FontFamily<'a> {
    let own = &style.font_family.0;
    let named = own.iter().filter_map(|family| match family {
        FamilyName::Named(name) => Some(FontFamilyName::named(name)),
        FamilyName::Generic(_) => None,
    });
    let generic = own.iter().filter_map(|family| match family {
        FamilyName::Generic(name) => Some(FontFamilyName::Generic(generic_family(*name))),
        FamilyName::Named(_) => None,
    });
    let default =
        (!fonts.default_family.is_empty()).then(|| FontFamilyName::named(fonts.default_family));
    let families = named
        .chain(default)
        .chain(FontFamilyName::parse_css_list(language_families).filter_map(Result::ok))
        .chain(generic)
        .chain(fonts.loaded.iter().map(|name| FontFamilyName::named(name)))
        .collect();
    FontFamily::List(Cow::Owned(families))
}

fn generic_family(generic: values::GenericFamily) -> GenericFamily {
    use values::GenericFamily as G;
    match generic {
        G::Serif => GenericFamily::Serif,
        G::SansSerif => GenericFamily::SansSerif,
        G::Monospace => GenericFamily::Monospace,
        G::Cursive => GenericFamily::Cursive,
        G::Fantasy => GenericFamily::Fantasy,
        G::SystemUi => GenericFamily::SystemUi,
        G::Math => GenericFamily::Math,
    }
}

fn line_height(value: &values::LineHeight, font_size: f32) -> LineHeight {
    match value {
        // The ascent, descent and gap of the font, which parley rounds as
        // Chromium does.
        values::LineHeight::Normal => LineHeight::MetricsRelative(1.0),
        values::LineHeight::Number(number) => LineHeight::Absolute(text_unit(number * font_size)),
        values::LineHeight::Length(length) => LineHeight::Absolute(match length {
            values::LengthPercentage::Length(values::Length::Px(px)) => text_unit(*px),
            _ => 0.0,
        }),
    }
}

pub(super) fn vertical_align(value: values::VerticalAlign) -> VerticalAlign {
    match value {
        values::VerticalAlign::Baseline => VerticalAlign::BASELINE,
        values::VerticalAlign::Top => VerticalAlign::TOP,
        values::VerticalAlign::Middle => VerticalAlign::MIDDLE,
        values::VerticalAlign::Bottom => VerticalAlign::BOTTOM,
    }
}

/// The font size that text of `style` is shaped at, in px. It is a whole
/// number of 64ths of a px, as in Chromium on Linux.
fn font_size(style: &ComputedStyle) -> f32 {
    layout_unit(bounded(style.font_size, MAX_FONT_SIZE).max(0.0))
}

/// `value` truncated to a 64th of a px, from 0 to [`MAX_LENGTH`].
fn text_unit(value: f32) -> f32 {
    layout_unit(bounded(value, MAX_LENGTH).max(0.0))
}

/// `value` within `-max..=max`, or 0 if it is not a number.
fn bounded(value: f32, max: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(-max, max)
    }
}
