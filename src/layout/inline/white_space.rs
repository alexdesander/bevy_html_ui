//! White space across the pieces of inline content: which characters
//! collapse, and what follows each piece.
//!
//! parley collapses white space inside a text, but it does not see through
//! the boxes at element edges. The walk therefore trims texts itself, from
//! what comes before and after them.

use super::{ContentSource, spans::InlineItem, walk::LINE_SEPARATOR};
use crate::{css::values::WhiteSpace, layout::text::OBJECT, style::ComputedStyle};

/// Whether `white-space` collapses the character `char`.
pub(super) fn collapsible(char: char, white_space: WhiteSpace) -> bool {
    match white_space {
        WhiteSpace::Normal | WhiteSpace::Nowrap => char.is_ascii_whitespace(),
        WhiteSpace::PreLine => matches!(char, ' ' | '\t'),
        WhiteSpace::Pre | WhiteSpace::PreWrap => false,
    }
}

/// The character as it is shown: a space for collapsible white space.
pub(super) fn shown(char: char, white_space: WhiteSpace) -> char {
    if collapsible(char, white_space) {
        ' '
    } else {
        char
    }
}

/// What comes after an item of an inline root's content.
///
/// "Content" is text that white space processing keeps, a forced break or an
/// atomic inline.
#[derive(Clone, Copy)]
pub(super) struct Ahead {
    /// Whether the line ends before any more content: the next content is a
    /// forced break, or there is none. Collapsible white space goes there.
    pub(super) line_ends: bool,
    /// The first character of the next content, without the collapsible white
    /// space before it.
    pub(super) content: Option<char>,
    /// The first character of the next text or box as shown, which is a space
    /// for collapsible white space.
    pub(super) first: Option<char>,
}

/// What comes after each of `items`, in a root of the style `root`.
pub(super) fn look_ahead(
    items: &[InlineItem],
    root: &ComputedStyle,
    source: ContentSource<'_>,
) -> Vec<Ahead> {
    let mut entries = describe_items(items, root, source);
    // From the back, replace what each item is by what comes after it.
    let mut next = Ahead {
        line_ends: true,
        content: None,
        first: None,
    };
    for entry in entries.iter_mut().rev() {
        let own = std::mem::replace(entry, next);
        if own.content.is_some() {
            next.line_ends = own.line_ends;
            next.content = own.content;
        }
        if own.first.is_some() {
            next.first = own.first;
        }
    }
    entries
}

/// What each item is to the items before it. The `white-space` of the element
/// around a text decides which of its characters count.
fn describe_items(
    items: &[InlineItem],
    root: &ComputedStyle,
    ContentSource { dom, styles, .. }: ContentSource<'_>,
) -> Vec<Ahead> {
    let mut parents = vec![root];
    let mut entries = Vec::with_capacity(items.len());
    for item in items {
        let parent = parents.last().copied().unwrap_or(root);
        let white_space = parent.white_space;
        let (content, first) = match *item {
            InlineItem::Text(node) => {
                let text = node.text(dom, styles).unwrap_or("");
                (
                    text.chars().find(|&char| !collapsible(char, white_space)),
                    text.chars().next().map(|char| shown(char, white_space)),
                )
            }
            InlineItem::Br(_) => (Some(LINE_SEPARATOR), Some(LINE_SEPARATOR)),
            InlineItem::Atomic(_) => (Some(OBJECT), Some(OBJECT)),
            _ => (None, None),
        };
        entries.push(Ahead {
            line_ends: matches!(item, InlineItem::Br(_)),
            content,
            first,
        });
        match *item {
            InlineItem::Open { node, .. } => parents.push(styles.of(node).unwrap_or(parent)),
            InlineItem::Close { .. } if parents.len() > 1 => {
                parents.pop();
            }
            _ => {}
        }
    }
    entries
}
