//! Makes documents from source, without the plugin.

use std::{collections::HashMap, path::Path, sync::Arc};

use super::ui_common::AhemFonts;
use crate::{
    Document, FontEnv, Fonts, Location, Viewport,
    css::{LoadedSheet, Stylesheet, expand_sheets},
    html,
};

impl Default for AhemFonts {
    fn default() -> Self {
        Self::new()
    }
}

/// The document of `source` with its styles. `sheets` are the files that it
/// can link or import, by path. The size of `viewport` is in CSS px.
pub(super) fn document(
    source: &str,
    sheets: &HashMap<String, String>,
    (width, height): (f32, f32),
    scale: f32,
) -> Document {
    let parsed = html::parse(source).unwrap();
    let mut load = |url: &str, importer: Option<&str>| {
        let path = importer
            .and_then(|name| Path::new(name).parent())
            .unwrap_or(Path::new(""))
            .join(url);
        let url = path.to_str()?.to_owned();
        Some(LoadedSheet {
            sheet: Arc::new(Stylesheet::parse(sheets.get(&url)?, Location::START).0),
            url,
        })
    };
    let mut inline = |css: &str, location| Arc::new(Stylesheet::parse(css, location).0);
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes);
    document.set_sheets(expand_sheets(&parsed.styles, &mut load, &mut inline).0);
    document.set_viewport(Viewport {
        width,
        height,
        scale,
    });
    document
}

/// What a document needs to use `fonts`.
pub(super) fn font_env<'a>(
    fonts: &'a mut Fonts,
    layout: &'a mut parley::LayoutContext<u32>,
) -> FontEnv<'a> {
    let generation = fonts.generation();
    let (fonts, _, default_family, languages) = fonts.parts();
    FontEnv {
        fonts,
        default_family,
        languages,
        generation,
        layout,
    }
}
