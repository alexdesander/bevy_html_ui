//! How the dumps write names, strings, numbers and colors.

use std::fmt::Write;

use crate::{Dom, NodeId, Owner, Rect};

/// Writes `text` in double quotes. `"`, `\` and control characters are escaped
/// as in JSON.
pub fn quote(out: &mut String, text: &str) {
    out.push('"');
    escape(out, text);
    out.push('"');
}

/// Writes an id or a class.
///
/// It is escaped as by [`quote`], and also has a `\` before each `.`, `#`, `[`
/// and space. Those would otherwise look like the start of the next part of the
/// line.
pub fn escape_name(out: &mut String, name: &str) {
    for char in name.chars() {
        if matches!(char, '.' | '#' | '[' | ' ') {
            out.push('\\');
        }
        escape(out, char.encode_utf8(&mut [0; 4]));
    }
}

fn escape(out: &mut String, text: &str) {
    for char in text.chars() {
        match char {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0C' => out.push_str("\\f"),
            char if char < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(char));
            }
            char => out.push(char),
        }
    }
}

/// Writes the indentation of a line that is `depth` levels deep.
pub(super) fn indent(out: &mut String, depth: usize) {
    out.extend(std::iter::repeat_n("  ", depth));
}

/// An element as `tag#id`, or `?` for a node that is gone.
fn element(dom: &Dom, node: NodeId) -> String {
    let Some(tag) = dom.tag(node) else {
        return "?".to_owned();
    };
    let mut name = tag.to_owned();
    if let Some(id) = dom.id(node).filter(|id| !id.is_empty()) {
        name.push('#');
        escape_name(&mut name, id);
    }
    name
}

/// An element as `tag#id.class1.class2`, or `?` for a node that is gone.
pub(crate) fn element_with_classes(dom: &Dom, node: NodeId) -> String {
    let mut name = element(dom, node);
    for class in dom.classes(node) {
        name.push('.');
        escape_name(&mut name, class);
    }
    name
}

/// An element as `tag#id`, with its pseudo-element after it, such as
/// `tag#id::before`. The caret of a field and the underline of composed text in
/// it are `tag#id caret` and `tag#id composition`.
pub(super) fn owner(dom: &Dom, owner: Owner) -> String {
    let node = owner.node();
    let mut name = element(dom, node);
    if let Some(pseudo) = owner.pseudo() {
        name.push_str(pseudo.as_str());
    }
    if owner == Owner::value_of(node) {
        name.push_str(" caret");
    } else if owner == Owner::composition_of(node) {
        name.push_str(" composition");
    }
    name
}

/// `x y width height`.
pub(super) fn rect(rect: Rect) -> String {
    numbers([rect.x, rect.y, rect.width, rect.height])
}

/// Numbers with spaces between them, each as [`number`] gives it.
pub(super) fn numbers(numbers: impl IntoIterator<Item = f32>) -> String {
    let numbers: Vec<String> = numbers
        .into_iter()
        .map(|value| number(value).to_string())
        .collect();
    numbers.join(" ")
}

/// `value`, but 0 for -0, as JavaScript prints it. Its `Display` is the
/// shortest form that stands for the same number.
pub(super) fn number(value: f32) -> f32 {
    value + 0.0
}

/// `#rrggbbaa`.
pub(super) fn color([r, g, b, a]: [u8; 4]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
}
