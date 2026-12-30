//! Where a line may break: the rules of Chromium, with exceptions for the
//! boxes that inline layout puts into the text.
//!
//! parley puts a U+FFFC into the text for each inline box. The one of an edge
//! box and that of an atomic inline look the same, so a mark before the box of
//! an edge tells them apart.

use parley::{CHROMIUM_LINE_BREAK_OVERRIDE, LineBreakContext, LineBreakOverrideFn};

/// The character before the edge box that starts an element or belongs to a
/// `<br>`. It is a word joiner, before which text breaks only after a space.
pub(in crate::layout) const START_MARK: char = '\u{2060}';

/// The character before the edge box that ends an element.
pub(in crate::layout) const END_MARK: char = '\u{2061}';

/// The character that parley puts into the text for an in-flow inline box.
pub(in crate::layout) const OBJECT: char = '\u{FFFC}';

/// [`line_break`] in the form that parley takes.
pub(in crate::layout) static LINE_BREAK: &LineBreakOverrideFn =
    &(line_break as fn(LineBreakContext) -> Option<bool>);

/// Whether a line may break at `context`. `None` leaves it to parley.
///
/// It may not break:
///
/// - inside an edge box, between its mark and its U+FFFC;
/// - after an edge box, or before one that ends an element;
/// - between a tab and its box.
///
/// Around an edge box, the text breaks between a character and the copy of it
/// that inline layout puts beside the box. Everywhere else the rules of
/// Chromium decide.
fn line_break(context: LineBreakContext) -> Option<bool> {
    let is_mark = |char: char| char == START_MARK || char == END_MARK;
    let inside = (is_mark(context.before) || context.before == '\t') && context.after == OBJECT;
    let after = context.before == OBJECT && context.before_before.is_some_and(is_mark);
    if inside || after || context.after == END_MARK {
        return Some(false);
    }
    CHROMIUM_LINE_BREAK_OVERRIDE(context)
}
