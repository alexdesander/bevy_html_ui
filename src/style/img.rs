//! What the attributes of an `<img>` say: the image to show, and the size and
//! the ratio that it has until the image is loaded.

use std::{collections::HashMap, sync::Arc};

use crate::{
    Dom, Location, NodeId,
    css::values::{Image, Length, LengthPercentage},
    dom::is_html_whitespace,
};

/// The attributes of an `<img>` that its style depends on.
pub(super) const ATTRIBUTES: [&str; 3] = ["src", "width", "height"];

/// Whether `node` is an `<img>`.
pub(crate) fn is_img(dom: &Dom, node: NodeId) -> bool {
    dom.tag(node) == Some("img")
}

/// Where the `src` of each `<img>` is in the source it was parsed from.
///
/// The text is that of the `src` in the source. The location holds only as
/// long as the element still has this text.
pub(crate) type SourceLocations = HashMap<NodeId, (Arc<str>, Location)>;

/// What the attributes of an `<img>` say.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Img {
    /// What its `src` names, if anything.
    pub(super) source: Image,
    /// The numbers of its `width` and `height`, if both have one above zero.
    pub(super) ratio: Option<(f32, f32)>,
}

impl Img {
    /// What the attributes of the `<img>` `node` say. `sources` tells where
    /// its `src` is.
    pub(super) fn of(dom: &Dom, node: NodeId, sources: &SourceLocations) -> Img {
        let text = dom.attribute(node, "src").unwrap_or_default();
        let url = text.trim_matches(is_html_whitespace);
        let source = if url.is_empty() {
            Image::None
        } else {
            let location = sources.get(&node).filter(|(of, _)| **of == *text);
            Image::url(url).named(None, location.map(|&(_, location)| location))
        };
        let side = |name: &str| match dimension(dom.attribute(node, name)?)? {
            LengthPercentage::Length(Length::Px(px)) if px > 0.0 => Some(px),
            _ => None,
        };
        Img {
            source,
            ratio: side("width").zip(side("height")),
        }
    }
}

/// The length or percentage that the text of a `width` or `height` attribute
/// gives, if it gives one.
///
/// It is read as Chromium does: white space, then digits, then a fraction or
/// none. A `%` after them makes it a percentage and a `*` makes it invalid.
/// Anything else after them is ignored.
pub(super) fn dimension(text: &str) -> Option<LengthPercentage> {
    let text = text.trim_start_matches(is_html_whitespace);
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let mut length = digits(text);
    if length == 0 {
        return None;
    }
    if text[length..].starts_with('.') {
        length += 1 + digits(&text[length + 1..]);
    }
    let number: f32 = text[..length].parse().ok()?;
    match text[length..].chars().next() {
        Some('*') => None,
        Some('%') => Some(LengthPercentage::Percentage(number.min(f32::MAX) / 100.0)),
        _ => Some(LengthPercentage::Length(Length::Px(number.min(f32::MAX)))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dimension_is_a_number_after_white_space_with_a_percent_sign_or_anything_else_behind_it() {
        let px = |px: f32| Some(LengthPercentage::Length(Length::Px(px)));
        let percent = |percent: f32| Some(LengthPercentage::Percentage(percent / 100.0));
        for (text, expected) in [
            ("100", px(100.0)),
            (" \t\n\x0c\r100", px(100.0)),
            ("100px", px(100.0)),
            ("100 200", px(100.0)),
            ("100.5", px(100.5)),
            ("100.5.5", px(100.5)),
            ("100.", px(100.0)),
            ("1e2", px(1.0)),
            ("0x10", px(0.0)),
            ("1,000", px(1.0)),
            ("0", px(0.0)),
            ("50%", percent(50.0)),
            ("50.5%x", percent(50.5)),
            ("50 %", px(50.0)),
            ("100\u{e9}", px(100.0)),
            ("", None),
            ("abc", None),
            (".5", None),
            ("+1", None),
            ("-1", None),
            ("*", None),
            ("2*", None),
            ("\x0b1", None),
            ("\u{663}", None),
        ] {
            assert_eq!(dimension(text), expected, "{text:?}");
        }
        let long = "9".repeat(400);
        assert_eq!(dimension(&long), px(f32::MAX));
        let percentage = dimension(&format!("{long}%"));
        assert_eq!(percentage, percent(f32::MAX));
    }
}
