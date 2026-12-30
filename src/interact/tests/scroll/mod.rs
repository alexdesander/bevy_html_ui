//! Scrolling by input, by topic.

mod bars;
mod glide;
mod random;
mod user;

use std::time::Duration;

use super::*;
use crate::{
    Clock,
    layout::{Axis, ScrollbarHit},
};

/// Dispatches what waits for the frame, as `scroll`.
fn frame(document: &mut Document) {
    document.paint();
    document.update_bindings(&Named::default(), &Formatters::new());
}

fn key(key: Key, modifiers: Modifiers) -> Input {
    Input::Key(KeyInput {
        key,
        code: "KeyX".into(),
        pressed: true,
        repeat: false,
        modifiers,
    })
}

/// A 200 px box that scrolls 800 px down: its thumb is 40 px long and
/// travels 160 px.
const BAR_CSS: &str = "body { margin: 0 } \
    #s { position: absolute; left: 0; top: 0; width: 200px; height: 200px; overflow-y: scroll; overflow-x: hidden } \
    #s div { height: 1000px }";

fn bar_document(css: &str) -> (Document, NodeId) {
    let mut document = new_document(css, "<div id=\"s\"><div></div></div>", VIEWPORT);
    document.paint();
    let s = id(&document, "s");
    (document, s)
}

const VERTICAL: Axis = Axis::Vertical;
const THUMB: ScrollbarHit = ScrollbarHit::Thumb { axis: VERTICAL };

/// A fresh build of `document`'s tree with the sheet `css`, the same
/// viewport, scroll offsets and scrollbar parts.
fn fresh(document: &Document, css: &str) -> Document {
    let mut fresh = Document::new(document.dom().clone());
    fresh.set_sheets(vec![sheet(css)]);
    fresh.set_viewport(document.viewport());
    fresh.paint();
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        if let Some((x, y)) = document.scroll_offset(node) {
            fresh.scroll_to_with(node, x, y, ScrollBehavior::Instant);
        }
        fresh.set_scrollbar_part(node, document.scrollbar_part(node));
    }
    fresh.paint();
    fresh
}

/// Sets the real clock to `ms` and updates.
fn at_ms(document: &mut Document, ms: u64) {
    document.set_clock(Clock {
        scene: Duration::ZERO,
        real: Duration::from_millis(ms),
    });
    document.paint();
}

const STYLED_CSS: &str = "#s::-webkit-scrollbar { width: 15px } \
    #s::-webkit-scrollbar-thumb { background: rgb(10, 0, 0) } \
    #s::-webkit-scrollbar-thumb:hover { background: rgb(20, 0, 0) } \
    #s::-webkit-scrollbar-thumb:active { background: rgb(30, 0, 0) } \
    #s::-webkit-scrollbar-track:active { background: rgb(0, 0, 40) }";
