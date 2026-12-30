//! Tests of the display list. Each file has the tests of one topic, and this one
//! has what they share.

mod backgrounds;
mod border_images;
mod boxes;
mod clips;
mod groups;
mod hit;
mod limits;
mod order;
mod revision;
mod shadows;
mod text;
mod transforms;

use super::*;
use crate::{
    Document, NodeId, Rect, Viewport, dump,
    test_support::{LayOut, Random, new_document},
};

/// A painted document with the content `body` in its body and the author sheet
/// `css`. Its viewport is 800 by 600 CSS px at `scale`.
fn painted_at(css: &str, body: &str, scale: f32) -> Document {
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        scale,
    };
    let mut document = new_document(css, body, viewport);
    document.paint();
    document
}

/// Like [`painted_at`] at scale 1, with the font Ahem at 10px and no margin on
/// the body.
fn painted(css: &str, body: &str) -> Document {
    painted_at(
        &format!("body {{ margin: 0; font: 10px Ahem }} {css}"),
        body,
        1.0,
    )
}

/// The lines of the dump that start with `start`.
fn lines(document: &Document, start: &str) -> Vec<String> {
    dump::display_list(document)
        .lines()
        .filter(|line| line.starts_with(start))
        .map(str::to_owned)
        .collect()
}

/// The items in painting order, each as `kind element`.
fn order(document: &Document) -> Vec<String> {
    dump::display_list(document)
        .lines()
        .filter(|line| !line.starts_with("clip "))
        .map(|line| line.split(' ').take(2).collect::<Vec<_>>().join(" "))
        .collect()
}
