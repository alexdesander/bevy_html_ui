//! Tests of whole updates.
//!
//! An update redoes only what a change affects. These tests check that the
//! result is still the same as that of a new document, and that the update
//! really left out the rest:
//!
//! - `random_changes`, `style_changes`: random sequences of changes to random
//!   documents
//! - `single_changes`, `transforms`, `backgrounds`, `tree_changes`,
//!   `pseudo_elements`, `pointer`: single changes and the work that they cost
//! - `limits`: updates that run out of steps
//! - `scrolling`, `scrollbars`, `animations`, `controls`, `flex`: one feature
//!   each, partly with random sequences
//! - `debug_boxes`, `debug_highlight`, `debug_rules`: what the inspector reads
//!
//! The helpers are in `check`, which compares documents, in `random_dom`,
//! `random_sheets`, `random_looks` and `random_run`, which make random
//! documents and changes, and in this file.

mod animations;
mod backgrounds;
mod check;
mod controls;
mod debug_boxes;
mod debug_highlight;
mod debug_rules;
mod flex;
mod limits;
mod pointer;
mod pseudo_elements;
mod random_changes;
mod random_dom;
mod random_looks;
mod random_run;
mod random_sheets;
mod scrollbars;
mod scrolling;
mod single_changes;
mod style_changes;
mod transforms;
mod tree_changes;

// The tests of the renderer run the same sequences.
#[cfg(feature = "plugin")]
pub(crate) use animations::motion_sequence;
#[cfg(feature = "plugin")]
pub(crate) use random_changes::random_updates;
#[cfg(feature = "plugin")]
pub(crate) use scrolling::scroll_sequence;
#[cfg(feature = "plugin")]
pub(crate) use style_changes::style_updates;

use std::collections::HashSet;

use check::*;

use crate::{
    Axis, Document, Dom, ElementState, ImageBase, Location, NodeId, ScrollbarHit, ScrollbarPart,
    Viewport, Work,
    css::{PropertyId, PseudoElement, SheetEntry, Stylesheet},
    html,
    layout::{BoxId, tests::COMPUTED},
    paint::Item,
    test_support::{Random, TestFonts},
};

fn sheet(css: &str) -> SheetEntry {
    let (sheet, diagnostics) = Stylesheet::parse(css, Location::START);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    SheetEntry {
        sheet: std::sync::Arc::new(sheet),
        conditions: Vec::new(),
        base: ImageBase::Document,
    }
}

const VIEWPORTS: [Viewport; 5] = [
    Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    },
    Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.5,
    },
    Viewport {
        width: 250.0,
        height: 400.0,
        scale: 1.0,
    },
    Viewport {
        width: 640.0,
        height: 480.0,
        scale: 2.0,
    },
    Viewport {
        width: 520.0,
        height: 300.0,
        scale: 1.5,
    },
];

/// A document with `body` and the sheet `css`, updated in a viewport of 800 by
/// 600 px, with its fonts and sheets.
fn updated(css: &str, body: &str) -> (Document, TestFonts, Vec<SheetEntry>) {
    let source = format!("<!DOCTYPE html>\n<html><head></head><body>{body}</body></html>");
    let mut document = Document::new(html::parse(&source).unwrap().dom);
    let sheets = vec![sheet(css)];
    document.set_sheets(sheets.clone());
    document.set_viewport(VIEWPORTS[0]);
    let mut fonts = TestFonts::ahem();
    document.update(&mut fonts.env());
    (document, fonts, sheets)
}

/// Updates `document`. Returns the work of that and the boxes whose layout was
/// computed.
fn update(document: &mut Document, fonts: &mut TestFonts) -> (Work, Vec<BoxId>) {
    let before = *document.work();
    COMPUTED.with_borrow_mut(Vec::clear);
    document.update(&mut fonts.env());
    let work = *document.work() - before;
    (work, COMPUTED.with_borrow(Vec::clone))
}

/// The element with the id `id`.
fn by_id(document: &Document, id: &str) -> NodeId {
    document.dom().element_by_id(id).unwrap()
}

/// An updated document of about 1,000 elements with text, with its fonts and
/// sheets.
///
/// It has 67 sections. In each are a flex row of paragraphs, a box, a list, and
/// a paragraph in two wrappers.
fn thousand_elements() -> (Document, TestFonts, Vec<SheetEntry>) {
    let section = "<section><div class=\"row\"><p>Text <b>bold</b> more</p><p>Second</p></div>\
                   <div class=\"box\"><span>label</span><i class=\"ib\">x</i></div>\
                   <ul><li>one</li><li>two</li><li>three</li></ul>\
                   <div class=\"wrap\"><div class=\"inner\"><p>deep text</p></div></div></section>";
    let css = "body { margin: 0; font: 10px/1.2 Ahem } .row { display: flex; gap: 4px } \
               .box { padding: 2px; border: 1px solid } .ib { display: inline-block; width: 20px } \
               section { margin: 2px 0 } .hot { color: rgb(200, 0, 0) } .gone { display: none }";
    let updated = updated(css, &section.repeat(67));
    let dom = updated.0.dom();
    let elements = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node).is_some())
        .count();
    assert!(elements >= 1000, "{elements}");
    updated
}

/// The 31st section of [`thousand_elements`].
fn section(document: &Document) -> NodeId {
    let dom = document.dom();
    dom.children(dom.body().unwrap()).nth(30).unwrap()
}

/// The node that `path` leads to from `node`. It has one index per level, among
/// the children.
fn child_at(dom: &Dom, node: NodeId, path: &[usize]) -> NodeId {
    path.iter()
        .fold(node, |node, &index| dom.children(node).nth(index).unwrap())
}
