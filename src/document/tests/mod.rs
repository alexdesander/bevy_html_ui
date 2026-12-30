//! Tests of styling: what each element's computed style is, which problems are
//! reported, and what an update styles again.
//!
//! The tests of whole updates, up to the display list, are in `update_tests`.

mod cascade;
mod custom_properties;
mod diagnostics;
mod steps;
mod updates;
mod var_model;

use super::{Document, Viewport};
use crate::{
    Location, StyleDiagnostic, StyleOrigin, css::PropertyId, html, limits::MAX_STYLE_STEPS,
    test_support::sheet,
};

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
    scale: 1.0,
};

/// A document with `body` and the author sheet `css`, styled in a viewport of
/// 800 by 600 px, and the diagnostics of that.
fn styled(css: &str, body: &str) -> (Document, Vec<StyleDiagnostic>) {
    let source = format!("<!DOCTYPE html>\n<html><head></head><body>{body}</body></html>");
    let parsed = html::parse(&source).unwrap();
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes);
    document.set_sheets(vec![sheet(css)]);
    document.set_viewport(VIEWPORT);
    let diagnostics = document.update_styles();
    (document, diagnostics)
}

/// The computed value of `property` on the element with the id `id`.
fn value(document: &Document, id: &str, property: &str) -> String {
    let node = document.dom().element_by_id(id).unwrap();
    let property = PropertyId::from_name(property).unwrap();
    document.style(node).unwrap().get(&property).to_css()
}

/// How many diagnostics say that the styling pass ran out of steps.
fn exhausted(diagnostics: &[StyleDiagnostic]) -> usize {
    let message = format!("more than {MAX_STYLE_STEPS} steps");
    let found: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.diagnostic.message.contains(&message))
        .collect();
    for diagnostic in &found {
        // It belongs to the pass, not to a sheet.
        assert_eq!(diagnostic.origin, StyleOrigin::Document);
        assert_eq!(diagnostic.diagnostic.location, Location::START);
    }
    found.len()
}

/// Calls `check` with a rule for `#a` that has `declarations` in the given
/// order, and again in the reverse order.
fn in_either_order(declarations: &[String], check: impl Fn(&Document, &[StyleDiagnostic])) {
    for reversed in [false, true] {
        let mut declarations = declarations.to_vec();
        if reversed {
            declarations.reverse();
        }
        let css = format!("#a {{ {} }}", declarations.join("; "));
        let (document, diagnostics) = styled(&css, "<p id=\"a\"></p>");
        check(&document, &diagnostics);
    }
}
