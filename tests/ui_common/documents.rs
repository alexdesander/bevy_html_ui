//! A case as a document, with its style sheets and images.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use bevy_html_ui::{
    Document, ImageBase, ImageSource, ImageState, Location, UsedImage, Viewport,
    css::{LoadedSheet, Stylesheet, expand_sheets},
    html,
};

use super::{case_name, png_size};

/// The viewport that the recorder gives Chromium.
const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
    scale: 1.0,
};

/// A case as this crate parses it, or a message that it rejects it.
pub fn parsed(case: &Path) -> Result<html::Parsed, String> {
    let source = fs::read_to_string(case).unwrap();
    html::parse(&source)
        .map_err(|error| format!("{}: bevy_html_ui rejects it: {error}", case_name(case)))
}

/// The document of a case in the recorder's viewport, styled but not laid
/// out. Its sheets and images are loaded.
pub fn styled_document(case: &Path) -> Result<Document, String> {
    styled_document_in(case, VIEWPORT)
}

/// [`styled_document`] in another viewport.
pub fn styled_document_in(case: &Path, viewport: Viewport) -> Result<Document, String> {
    let parsed = parsed(case)?;
    let start = Location { line: 1, column: 1 };
    let dir = case.parent().unwrap();
    // A URL resolves against the directory of the sheet that imports it, and
    // a resolved URL is a path relative to `dir`.
    let mut load = |url: &str, importer: Option<&str>| {
        let url = match importer.and_then(|importer| Path::new(importer).parent()) {
            Some(base) => base.join(url),
            None => PathBuf::from(url),
        };
        let css = fs::read_to_string(dir.join(&url)).ok()?;
        Some(LoadedSheet {
            sheet: Arc::new(Stylesheet::parse(&css, start).0),
            url: url.to_string_lossy().into_owned(),
        })
    };
    let mut inline = |css: &str, location| Arc::new(Stylesheet::parse(css, location).0);
    let (sheets, _) = expand_sheets(&parsed.styles, &mut load, &mut inline);
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes);
    document.set_sheets(sheets);
    document.set_viewport(viewport);
    document.update_styles();
    set_images(&mut document);
    Ok(document)
}

/// The directory of the image files that every case finds beside it.
pub fn images_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui/images")
}

/// The file that an image of a case names, if [`images_dir`] has it. Cases
/// and their sheets name these files as if they lay beside them.
pub fn image_file(source: &ImageSource) -> Option<Vec<u8>> {
    let dir = match &source.base {
        ImageBase::Document => None,
        ImageBase::Sheet(url) => Path::new(&**url).parent(),
    };
    let path = dir.unwrap_or(Path::new("")).join(&*source.url);
    fs::read(images_dir().join(path)).ok()
}

/// Gives each image of `document` the size of its file. An image without a
/// file fails.
fn set_images(document: &mut Document) {
    let images: Vec<UsedImage> = document.images().cloned().collect();
    for image in images {
        let state = match image_file(&image.source).as_deref().and_then(png_size) {
            Some((width, height)) => ImageState::Loaded { width, height },
            None => ImageState::Failed,
        };
        document.set_image(image.id, state);
    }
}
