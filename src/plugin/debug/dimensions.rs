//! The text about the box model of an element.

use crate::{Document, NodeId, Rect};
use std::fmt::Write;

/// The size of the content, and the widths of padding, border and margin, for
/// each fragment of the element.
///
/// The widths are in the order of CSS: top, right, bottom, left.
pub(super) fn dimensions(document: &Document, node: NodeId) -> String {
    let Some(model) = document.box_model(node, None) else {
        return String::new();
    };
    let mut out = String::new();
    for fragment in model.fragments {
        let content = fragment.content;
        let _ = writeln!(
            out,
            "Content  {} × {} px",
            pixels(content.width),
            pixels(content.height)
        );
        let mut sides = |name: &str, outer: Rect, inner: Rect| {
            let top = inner.y - outer.y;
            let left = inner.x - outer.x;
            let right = outer.width - inner.width - left;
            let bottom = outer.height - inner.height - top;
            let [top, right, bottom, left] = [top, right, bottom, left].map(pixels);
            let _ = writeln!(out, "{name}  {top}  {right}  {bottom}  {left}");
        };
        sides("Padding", fragment.padding, content);
        sides("Border", fragment.border, fragment.padding);
        sides("Margin", fragment.margin, fragment.border);
    }
    out
}

/// `value` with at most two decimals, and no zeros at the end.
fn pixels(value: f32) -> String {
    let text = format!("{value:.2}");
    if text == "-0.00" {
        return "0".into();
    }
    text.trim_end_matches('0').trim_end_matches('.').into()
}
