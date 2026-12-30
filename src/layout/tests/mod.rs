//! Tests of the whole of layout. Each file has the tests of one topic, and this
//! one has what they share.

mod benchmark;
mod boxes;
mod geometry;
mod languages;
mod limits;
mod parallel;
mod random;
mod text;
mod updates;

use std::cell::{Cell, RefCell};

use super::*;
use crate::{
    Document, Viewport,
    test_support::{LayOut, new_document},
};

thread_local! {
    /// The lowest stack address that layout reached on this thread.
    static STACK_LOW: Cell<usize> = const { Cell::new(usize::MAX) };
    /// A layout budget for this thread that is lower than the usual one.
    pub(crate) static LAYOUT_BUDGET: Cell<Option<u64>> = const { Cell::new(None) };
    /// The boxes whose layout was computed on this thread, in order.
    pub(crate) static COMPUTED: RefCell<Vec<BoxId>> = const { RefCell::new(Vec::new()) };
}

/// Notes that the layout of the box `id` is computed, and how deep into the
/// stack that is.
pub(super) fn note_computed(id: BoxId) {
    let marker = 0u8;
    let address = std::ptr::addr_of!(marker).addr();
    STACK_LOW.with(|low| low.set(low.get().min(address)));
    COMPUTED.with(|computed| computed.borrow_mut().push(id));
}

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
    scale: 1.0,
};

/// A document whose body holds `body`, with the author sheet `css`,
/// laid out in an 800x600 viewport.
fn laid_out(css: &str, body: &str) -> Document {
    let mut document = new_document(css, body, VIEWPORT);
    document.lay_out();
    document
}

fn rect(document: &Document, id: &str) -> Option<[f32; 4]> {
    let node = document.dom().element_by_id(id).unwrap();
    let rect = document.border_box(node)?;
    Some([rect.x, rect.y, rect.width, rect.height])
}

/// Asserts that every border box and text fragment of `document`, and
/// its content size, are finite; `case` names the document.
fn assert_finite(document: &Document, case: &str) {
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        let rects = document
            .text_fragments(node)
            .into_iter()
            .chain(document.border_box(node));
        for rect in rects {
            let numbers = [rect.x, rect.y, rect.width, rect.height];
            assert!(numbers.iter().all(|n| n.is_finite()), "{case}: {numbers:?}");
        }
    }
    let (width, height) = document.content_size();
    assert!(width.is_finite() && height.is_finite(), "{case}");
}

/// The boxes of the text node that is the first child of the element
/// with id `id`, as `[x, y, width, height]` rounded to a 64th of a px,
/// the precision of the fixtures.
fn text_rects(document: &Document, id: &str) -> Vec<[f32; 4]> {
    let element = document.dom().element_by_id(id).unwrap();
    let text = document.dom().first_child(element).unwrap();
    document
        .text_fragments(text)
        .iter()
        .map(|rect| [rect.x, rect.y, rect.width, rect.height].map(|n| (n * 64.0).round() / 64.0))
        .collect()
}

fn glyphs(document: &Document) -> Vec<(u64, u32)> {
    let mut glyphs = Vec::new();
    for inline in document
        .boxes
        .boxes
        .iter()
        .filter_map(|b| b.inline.as_ref())
    {
        for (_, run) in inline.text_runs() {
            let font = run.glyph_run.run().font().data.id();
            glyphs.extend(run.glyph_run.glyphs().map(|glyph| (font, glyph.id)));
        }
    }
    glyphs
}
