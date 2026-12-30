//! Text decorations: the underlines and strikethroughs that reach a text.

use crate::{
    Dom, Owner,
    css::values::{Color, Position},
    style::{ComputedStyle, Styles},
};

/// A line drawn through text, in the color of the element that draws it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Decoration {
    pub(crate) line: DecorationLine,
    pub(crate) color: Color,
}

/// The kinds of `text-decoration-line`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DecorationLine {
    Underline,
    LineThrough,
}

/// Appends the decorations that an element of `style` adds to its text.
pub(super) fn push_decorations(decorations: &mut Vec<Decoration>, style: &ComputedStyle) {
    let lines = style.text_decoration_line;
    for (on, line) in [
        (lines.underline, DecorationLine::Underline),
        (lines.line_through, DecorationLine::LineThrough),
    ] {
        if on {
            decorations.push(Decoration {
                line,
                color: style.color,
            });
        }
    }
}

/// The decorations of the text directly in the block container `node`, those
/// of the outermost ancestor first.
///
/// They are its own and those of its ancestors, up to and including the
/// nearest atomic inline or out-of-flow box.
pub(super) fn block_decorations(dom: &Dom, styles: &Styles, node: Owner) -> Vec<Decoration> {
    // Collected from the inside out, then reversed.
    let mut decorations = Vec::new();
    let mut next = Some(node);
    while let Some(node) = next {
        let Some(style) = styles.of(node) else {
            break;
        };
        let mut own = Vec::new();
        push_decorations(&mut own, style);
        decorations.extend(own.into_iter().rev());
        if style.is_atomic_inline()
            || matches!(style.position, Position::Absolute | Position::Fixed)
        {
            break;
        }
        next = node.parent(dom);
    }
    decorations.reverse();
    decorations
}
