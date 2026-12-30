//! Dumps computed styles and the rules that they come from.

use std::{cell::LazyCell, fmt::Write, path::Path};

use super::{
    format::{self, indent},
    nodes::write_tree,
};
use crate::{
    Document, MatchedRule, NodeId, Owner, StyleOrigin,
    css::{PropertyId, PseudoElement},
    style::ComputedStyle,
};

/// Dumps the tree like [`tree`](super::tree()), with the computed values of
/// `properties` below each element.
///
/// Each value has a line, one level deeper than its element. It is
/// `| property: value`, or `| ::before property: value` for a pseudo-element. A
/// pseudo-element without a box has the values that it has if no rule matches.
///
/// The values are those of the last [`update_styles`](Document::update_styles),
/// as [`ComputedStyle::get`] gives them. `transform` and `transform-origin`
/// depend on the size of the box, if there is one. They are those of the last
/// [`update_layout`](Document::update_layout).
pub fn styles(document: &Document, properties: &[(Option<PseudoElement>, PropertyId)]) -> String {
    write_tree(
        document.dom(),
        |_, _| {},
        |out, node, depth| {
            let Some(style) = document.style(node) else {
                return;
            };
            let unmatched = LazyCell::new(|| style.unmatched_pseudo());
            for (pseudo, property) in properties {
                indent(out, depth + 1);
                out.push_str("| ");
                let (owner, style) = match *pseudo {
                    None => (Owner::from(node), style),
                    Some(pseudo) => {
                        let _ = write!(out, "{} ", pseudo.as_str());
                        (
                            Owner::pseudo_of(node, pseudo),
                            document.pseudo_style(node, pseudo).unwrap_or(&*unmatched),
                        )
                    }
                };
                write_value(out, style, property, document.box_size(owner));
            }
        },
    )
}

/// Dumps every computed property of one element or pseudo-element, below a line
/// with its name. The values are the same as those of [`styles`]. Custom
/// properties come last, sorted by name.
///
/// The dump is empty if `node` has no style.
pub fn element_styles(document: &Document, node: NodeId, pseudo: Option<PseudoElement>) -> String {
    let Some(element) = document.style(node) else {
        return String::new();
    };
    let unmatched = LazyCell::new(|| element.unmatched_pseudo());
    let (owner, style) = match pseudo {
        Some(pseudo) => (
            Owner::pseudo_of(node, pseudo),
            document.pseudo_style(node, pseudo).unwrap_or(&*unmatched),
        ),
        None => (Owner::from(node), element),
    };
    let mut out = format::owner(document.dom(), owner);
    out.push('\n');
    let size = document.box_size(owner);
    let mut names: Vec<_> = style.custom.names().collect();
    names.sort_unstable();
    let custom = names.into_iter().cloned().map(PropertyId::Custom);
    for property in PropertyId::LONGHANDS.iter().cloned().chain(custom) {
        out.push_str("  | ");
        write_value(&mut out, style, &property, size);
    }
    out
}

/// Writes `property: value` for `property` of `style`, and ends the line. `size`
/// is that of the border box in CSS px, if there is one, as `getComputedStyle`
/// resolves some values with it.
fn write_value(
    out: &mut String,
    style: &ComputedStyle,
    property: &PropertyId,
    size: Option<(f32, f32)>,
) {
    let value = match size {
        Some(size) => style.get_in(property, size),
        None => style.get(property),
    };
    let _ = writeln!(out, "{}: {}", property.name(), value.to_css());
}

/// Dumps the rules that match an element or pseudo-element, those that win
/// first. Each has its specificity, its source and the declarations that were
/// accepted.
///
/// If there are more rules than the document lists, a last line says how many.
pub fn matched_rules(document: &Document, node: NodeId, pseudo: Option<PseudoElement>) -> String {
    let matched = document.count_matched_rules(node, pseudo);
    format_rules(&matched.rules, matched.total, |_| None)
}

/// Dumps `rules` of `total` as [`matched_rules`] does. `sheet_path` gives the
/// path of the sheet with an index, if it is known.
pub(crate) fn format_rules<'a>(
    rules: &[MatchedRule],
    total: usize,
    sheet_path: impl Fn(usize) -> Option<&'a Path>,
) -> String {
    let one_line = |text: &str| text.replace(['\r', '\n', '\x0c'], " ");
    let mut out = String::new();
    for rule in rules {
        out.push_str(&one_line(&rule.selector));
        if let Some(specificity) = rule.specificity {
            let (ids, classes) = (specificity.ids(), specificity.classes());
            let _ = write!(out, " ({ids},{classes},{})", specificity.types());
        }
        match rule.origin {
            StyleOrigin::Sheet(index) => {
                let _ = match sheet_path(index) {
                    Some(path) => write!(out, " {}", path.display()),
                    None => write!(out, " sheet {index}"),
                };
            }
            StyleOrigin::StyleAttribute(_) => out.push_str(" style attribute"),
            StyleOrigin::UserAgent => out.push_str(" default sheet"),
            StyleOrigin::Document => out.push_str(" document"),
        }
        if let Some(location) = rule.location {
            let _ = write!(out, ":{location}");
        }
        out.push('\n');
        for declaration in &rule.declarations {
            let important = if declaration.important {
                " !important"
            } else {
                ""
            };
            let _ = writeln!(out, "  | {}{important};", one_line(&declaration.text));
        }
    }
    if total > rules.len() {
        let _ = writeln!(out, "and {} more", total - rules.len());
    }
    out
}
