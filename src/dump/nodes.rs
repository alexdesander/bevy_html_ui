//! Dumps the tree of a document, one line per node.

use std::fmt::Write;

use super::format::{self, element_with_classes, indent, quote};
use crate::{Document, Dom, ElementState, NodeId, NodeKind};

/// Dumps the tree below the document node, one line per node. Each level is
/// indented by two more spaces.
///
/// - An element is `tag#id.class1.class2 [name="value" ...]`. The brackets hold
///   the other attributes, sorted by name. They are left out if there are none.
/// - A text node is a quoted string.
///
/// Strings are escaped as by [`quote`], and ids and classes as by
/// [`escape_name`](super::escape_name), so that no part of a line looks like
/// another. An empty `id` looks like none. A `class` attribute appears as its
/// distinct words.
pub fn tree(dom: &Dom) -> String {
    write_tree(dom, |_, _| {}, |_, _, _| {})
}

/// Dumps the tree like [`tree`], with the state of each form control after it.
///
/// The state is ` { kind value="..." checked indeterminate }`:
///
/// - the [`ControlKind`](crate::ControlKind),
/// - the current value as [`Dom::value`] gives it, which a label does not have,
/// - `checked` if the control matches `:checked`,
/// - `indeterminate` if it matches `:indeterminate`.
pub fn controls(dom: &Dom) -> String {
    write_tree(
        dom,
        |out, node| {
            let Some(kind) = dom.control_kind(node) else {
                return;
            };
            let _ = write!(out, " {{ {kind:?}");
            if let Some(value) = dom.value(node) {
                out.push_str(" value=");
                quote(out, &value);
            }
            let state = dom.state(node);
            if state.contains(ElementState::CHECKED) {
                out.push_str(" checked");
            }
            if state.contains(ElementState::INDETERMINATE) {
                out.push_str(" indeterminate");
            }
            out.push_str(" }");
        },
        |_, _, _| {},
    )
}

/// Dumps the tree like [`tree`], with the place of each node after it, as of
/// the last [`update_layout`](Document::update_layout).
///
/// - An element that has a box is followed by ` @ x y width height`, its border
///   box.
/// - A text node that is on a line is followed by
///   ` @ x y width height; x y width height ...`, its box on each line.
///
/// The numbers are in CSS px from the origin of the document, in their shortest
/// form.
pub fn boxes(document: &Document) -> String {
    write_tree(
        document.dom(),
        |out, node| {
            let rects = match document.dom().kind(node) {
                Some(NodeKind::Text(_)) => document.text_fragments(node),
                _ => document.border_box(node).into_iter().collect(),
            };
            for (index, rect) in rects.iter().enumerate() {
                let start = if index == 0 { " @" } else { ";" };
                let _ = write!(out, "{start} {}", format::rect(*rect));
            }
        },
        |_, _, _| {},
    )
}

/// Dumps the tree. `suffix` can add to the end of the line of each node, and
/// `below` can add lines below that of an element, whose depth it is given.
///
/// The recorder in `tools/ui-fixtures` writes the same lines from the tree of
/// Chromium. One of its tests compares the two.
pub(super) fn write_tree(
    dom: &Dom,
    mut suffix: impl FnMut(&mut String, NodeId),
    mut below: impl FnMut(&mut String, NodeId, usize),
) -> String {
    let mut out = String::new();
    for (node, level) in dom.descendants_with_depth(dom.root()) {
        let depth = level - 1;
        indent(&mut out, depth);
        match dom.kind(node) {
            Some(NodeKind::Element { .. }) => {
                out.push_str(&element_with_classes(dom, node));
                write_attributes(&mut out, dom, node);
                suffix(&mut out, node);
            }
            Some(NodeKind::Text(text)) => {
                quote(&mut out, text);
                suffix(&mut out, node);
            }
            // A child is always an element or a text node.
            Some(NodeKind::Document) | None => {}
        }
        out.push('\n');
        if dom.tag(node).is_some() {
            below(&mut out, node, depth);
        }
    }
    out
}

/// Writes ` [name="value" ...]` with the attributes of `node` except its id and
/// class, or nothing if there are none.
fn write_attributes(out: &mut String, dom: &Dom, node: NodeId) {
    let mut attributes: Vec<_> = dom
        .attributes(node)
        .filter(|(name, _)| !matches!(*name, "id" | "class"))
        .collect();
    if attributes.is_empty() {
        return;
    }
    attributes.sort_unstable();
    for (index, (name, value)) in attributes.iter().enumerate() {
        out.push_str(if index == 0 { " [" } else { " " });
        out.push_str(name);
        out.push('=');
        quote(out, value);
    }
    out.push(']');
}
