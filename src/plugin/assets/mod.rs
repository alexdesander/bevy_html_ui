//! The asset types of this UI and their loaders: HTML files, stylesheets,
//! fonts and images.
//!
//! Loading an HTML file also loads the stylesheets and fonts it names, and
//! those that its stylesheets import. Images load when an element uses them, in
//! [`instance`](super::instance).
//!
//! | File | What it holds |
//! | --- | --- |
//! | `html` | [`DocumentSource`] and its loader |
//! | `css` | [`SheetSource`], its loader, and the check for circular imports |
//! | `font` | [`Font`], its loader, and the systems that hand fonts to [`Fonts`](super::Fonts) |
//! | `image` | the loader of [`UiImage`] |
//! | `paths` | which file a URL names, and messages with a file's path |
//! | `read` | the content of a file as bytes or text |

mod css;
mod font;
mod html;
mod image;
mod paths;
mod read;
#[cfg(test)]
mod tests;

pub use css::SheetSource;
pub use font::Font;
pub(super) use font::{fonts_pending, register_fonts};
pub use html::DocumentSource;
pub(super) use image::ImageLoader;
pub(super) use paths::{located, resolve_url};
#[cfg(feature = "fluent")]
pub(crate) use read::read_text;

use crate::render::image::UiImage;
use bevy::{
    app::App,
    asset::{AssetApp, Handle},
};
use css::CssLoader;
use font::{FontLoader, RegisteredFontGeneration};
use html::HtmlLoader;
use std::path::PathBuf;

/// Stylesheet files by their paths.
type Sheets = Vec<(PathBuf, Handle<SheetSource>)>;

/// Registers the asset types and their loaders.
///
/// The loader of images needs the limits of the GPU, so
/// [`HtmlUiPlugin`](super::HtmlUiPlugin) adds it once there is a device.
pub(super) fn register(app: &mut App) {
    app.init_asset::<DocumentSource>()
        .init_asset::<SheetSource>()
        .init_asset::<Font>()
        .init_asset::<UiImage>()
        .init_resource::<RegisteredFontGeneration>()
        .register_asset_loader(HtmlLoader)
        .register_asset_loader(CssLoader::default())
        .register_asset_loader(FontLoader);
}
