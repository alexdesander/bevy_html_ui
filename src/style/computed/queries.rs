//! Questions about one style that more than one part of the crate asks.

use std::sync::Arc;

use super::ComputedStyle;
use crate::{
    ImageSource, Location,
    css::values::{Color, Content, Display, Image},
};

/// Backgrounds, borders and transforms.
impl ComputedStyle {
    /// Whether the element has a background, a shadow or a border image,
    /// whatever they show.
    pub(crate) fn is_decorated(&self) -> bool {
        self.has_background()
            || !self.rare.box_shadow.is_empty()
            || self.rare.border_image_source.is_some()
    }

    /// Whether the element has a background: a color that is not
    /// transparent, or an image, whatever it shows.
    pub fn has_background(&self) -> bool {
        !matches!(self.background_color, Color::Rgba { a: 0, .. })
            || self.rare.background_image.iter().any(Image::is_some)
    }

    /// Whether `transform` is not `none`. An identity counts too.
    pub(crate) fn is_transformed(&self) -> bool {
        !self.rare.transform.is_empty()
    }
}

/// Images.
impl ComputedStyle {
    /// The image files that the style names, each with where it is named.
    ///
    /// A pseudo-element that generates nothing names none.
    pub(crate) fn image_files(&self) -> impl Iterator<Item = (&Arc<ImageSource>, Location)> {
        let content = self.rare.img.iter().map(|img| &img.source);
        let layers = self.rare.background_image.iter();
        let border = std::iter::once(&self.rare.border_image_source);
        // Only a pseudo-element computes to `content: none`.
        let exists = self.rare.content != Content::None;
        let images = content.chain(layers).chain(border);
        images.filter(move |_| exists).filter_map(Image::file)
    }

    /// Whether the style names an image file.
    pub(in crate::style) fn names_files(&self) -> bool {
        self.image_files().next().is_some()
    }

    /// The image file that the `src` of an `<img>` names.
    pub(crate) fn source(&self) -> Option<&Arc<ImageSource>> {
        Some(self.rare.img.as_ref()?.source.file()?.0)
    }

    /// The width and height that the attributes of an `<img>` give, whose
    /// ratio it has until its image is there.
    pub(crate) fn attribute_ratio(&self) -> Option<(f32, f32)> {
        self.rare.img.as_ref()?.ratio
    }
}

/// Text and boxes.
impl ComputedStyle {
    /// The text that a pseudo-element with this style generates.
    ///
    /// Without a text, it generates no box either.
    pub(crate) fn generated_text(&self) -> Option<&str> {
        match &self.rare.content {
            Content::Text(text) => Some(text),
            Content::Normal | Content::None => None,
        }
    }

    /// Whether a pseudo-element with this style has boxes.
    pub(crate) fn generates(&self) -> bool {
        self.display != Display::None && self.generated_text().is_some()
    }

    /// The text that a text field or a select shows.
    pub(crate) fn control_text(&self) -> Option<&str> {
        self.rare.control.as_ref().map(|control| &*control.text)
    }

    /// Whether the element is an atomic inline: `inline-block`,
    /// `inline-flex`, or a control with `display: inline`.
    pub(crate) fn is_atomic_inline(&self) -> bool {
        match self.display {
            Display::InlineBlock | Display::InlineFlex => true,
            Display::Inline => self
                .rare
                .control
                .as_ref()
                .is_some_and(|look| look.kind.is_atomic()),
            _ => false,
        }
    }

    /// Whether the children of the element are flex items.
    pub(in crate::style) fn is_flex_container(&self) -> bool {
        matches!(self.display, Display::Flex | Display::InlineFlex)
    }
}
