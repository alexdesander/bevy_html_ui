//! Images: gradients and files, and how images are drawn in their boxes.

use std::sync::Arc;

use cssparser::{Parser, Token, serialize_string};

use super::{
    color::Color,
    gradient::{Gradient, parse_linear_gradient, parse_radial_gradient},
    keywords::keywords,
    length::LengthPercentage,
};
use crate::{
    ImageBase, ImageSource, Location,
    css::parsing::{Fail, nested, one_of},
};

/// An image: one layer of `background-image`.
#[derive(Clone, Debug)]
pub enum Image {
    /// `none`: a layer that paints nothing.
    None,
    /// `linear-gradient()` or `radial-gradient()`.
    Gradient(Arc<Gradient>),
    /// `url()`.
    Url {
        /// The file. Its base is the document's until the value is computed.
        source: Arc<ImageSource>,
        /// Where its declaration starts. Comparing images ignores it.
        location: Location,
    },
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Image::None, Image::None) => true,
            (Image::Gradient(a), Image::Gradient(b)) => Arc::ptr_eq(a, b) || a == b,
            (Image::Url { source: a, .. }, Image::Url { source: b, .. }) => {
                Arc::ptr_eq(a, b) || a == b
            }
            _ => false,
        }
    }
}

impl Image {
    /// Whether it is any image. The image may still paint nothing.
    pub fn is_some(&self) -> bool {
        !matches!(self, Image::None)
    }

    /// The image with `length` applied to its lengths and percentages, and
    /// `color` to its colors. `length` also gets whether the value must not be
    /// negative.
    pub(crate) fn map(
        &self,
        length: impl Fn(&LengthPercentage, bool) -> LengthPercentage,
        color: impl Fn(Color) -> Color,
    ) -> Image {
        match self {
            Image::Gradient(gradient) => Image::Gradient(Arc::new(gradient.map(length, color))),
            Image::None | Image::Url { .. } => self.clone(),
        }
    }

    /// How many color stops it has.
    pub(crate) fn stops(&self) -> usize {
        match self {
            Image::None | Image::Url { .. } => 0,
            Image::Gradient(gradient) => gradient.stops.len(),
        }
    }

    pub(crate) fn write_css(&self, out: &mut String) {
        match self {
            Image::None => out.push_str("none"),
            Image::Gradient(gradient) => gradient.write_css(out),
            Image::Url { source, .. } => {
                out.push_str("url(");
                let _ = serialize_string(&source.url, out);
                out.push(')');
            }
        }
    }

    /// The file at `url`, as the document names it.
    pub(crate) fn url(url: &str) -> Image {
        Image::Url {
            source: Arc::new(ImageSource {
                url: url.into(),
                base: ImageBase::Document,
            }),
            location: Location::START,
        }
    }

    /// The file it names and the location of its declaration, if it is a file.
    pub(crate) fn file(&self) -> Option<(&Arc<ImageSource>, Location)> {
        match self {
            Image::Url { source, location } => Some((source, *location)),
            Image::None | Image::Gradient(_) => None,
        }
    }

    /// The image with the base and the location of the file it names replaced
    /// by those given.
    pub(crate) fn named(&self, base: Option<&ImageBase>, location: Option<Location>) -> Image {
        let Image::Url {
            source,
            location: before,
        } = self
        else {
            return self.clone();
        };
        Image::Url {
            source: match base {
                Some(base) if *base != source.base => Arc::new(ImageSource {
                    url: source.url.clone(),
                    base: base.clone(),
                }),
                _ => source.clone(),
            },
            location: location.unwrap_or(*before),
        }
    }
}

keywords!(
    /// `image-rendering`: whether images are smoothed where they are drawn
    /// in another size than their own.
    ImageRendering {
        Auto = "auto",
        CrispEdges = "crisp-edges",
        Pixelated = "pixelated",
    }
);

keywords!(
    /// `object-fit`: how an image fits the content box of its element.
    ObjectFit {
        Fill = "fill",
        Contain = "contain",
        Cover = "cover",
        None = "none",
        ScaleDown = "scale-down",
    }
);

/// The image functions of CSS and Chromium that are not supported.
const UNSUPPORTED_IMAGES: &[&str] = &[
    "conic-gradient",
    "repeating-linear-gradient",
    "repeating-radial-gradient",
    "repeating-conic-gradient",
    "image-set",
    "src",
    "cross-fade",
    "paint",
    "-webkit-linear-gradient",
    "-webkit-radial-gradient",
    "-webkit-repeating-linear-gradient",
    "-webkit-repeating-radial-gradient",
    "-webkit-gradient",
    "-webkit-image-set",
    "-webkit-cross-fade",
];

/// The functions that may follow the URL in `url()`, which are not supported.
const URL_MODIFIERS: &[&str] = &["crossorigin", "integrity", "referrerpolicy"];

/// Parses `none` or an image.
pub(crate) fn parse_image(input: &mut Parser) -> Result<Image, Fail> {
    match input.next()?.clone() {
        Token::Ident(name) if name.eq_ignore_ascii_case("none") => Ok(Image::None),
        Token::UnquotedUrl(url) => Ok(Image::url(&url)),
        Token::Function(name) => {
            let gradient = if name.eq_ignore_ascii_case("url") {
                return nested(input, parse_url_arguments);
            } else if name.eq_ignore_ascii_case("linear-gradient") {
                nested(input, parse_linear_gradient)?
            } else if name.eq_ignore_ascii_case("radial-gradient") {
                nested(input, parse_radial_gradient)?
            } else if one_of(&name, UNSUPPORTED_IMAGES) {
                return Err(Fail::unsupported_function(&name));
            } else {
                return Err(Fail::Invalid);
            };
            Ok(Image::Gradient(Arc::new(gradient)))
        }
        _ => Err(Fail::Invalid),
    }
}

/// Parses the quoted URL in a `url()`.
fn parse_url_arguments(input: &mut Parser) -> Result<Image, Fail> {
    let url = input.expect_string_cloned()?;
    match input.next() {
        Err(_) => Ok(Image::url(&url)),
        Ok(Token::Function(name)) if one_of(name, URL_MODIFIERS) => {
            Err(Fail::unsupported_function(name))
        }
        Ok(_) => Err(Fail::Invalid),
    }
}
