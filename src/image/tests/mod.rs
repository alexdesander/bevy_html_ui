//! Tests of the image files in use, in documents that are laid out and painted.

mod files;
mod img;

use super::*;
use crate::{
    Document, StyleOrigin, Viewport, Work, dump,
    test_support::{LayOut, new_document, sheet},
};

const VIEWPORT: Viewport = Viewport {
    width: 100.0,
    height: 100.0,
    scale: 1.0,
};

/// A document with the sheet `css` and `body`, painted once.
fn painted(css: &str, body: &str) -> Document {
    let mut document = new_document(css, body, VIEWPORT);
    document.paint();
    document
}

/// The images as `url` or `sheet url`, in the order of their ids.
fn names(document: &Document) -> Vec<String> {
    document
        .images()
        .map(|image| match &image.source.base {
            ImageBase::Document => image.source.url.to_string(),
            ImageBase::Sheet(sheet) => format!("{sheet} {}", image.source.url),
        })
        .collect()
}

/// The image that an element names as `url`.
fn id_of(document: &Document, url: &str) -> ImageId {
    let mut images = document.images();
    images.find(|image| &*image.source.url == url).unwrap().id
}

fn load(document: &mut Document, url: &str, width: u32, height: u32) {
    let id = id_of(document, url);
    document.set_image(id, ImageState::Loaded { width, height });
}

fn fail(document: &mut Document, url: &str) {
    let id = id_of(document, url);
    document.set_image(id, ImageState::Failed);
}

/// The lines of the display list that paint an image file.
fn files(document: &Document) -> Vec<String> {
    dump::display_list(document)
        .lines()
        .filter(|line| line.contains(" file "))
        .map(str::to_owned)
        .collect()
}

/// The work of an update after `change`.
fn work(document: &mut Document, change: impl FnOnce(&mut Document)) -> Work {
    let before = *document.work();
    change(document);
    document.paint();
    *document.work() - before
}
