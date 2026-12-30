//! The units of text that the editing keys and the pointer work with. All
//! offsets are in bytes.
//!
//! - *Graphemes* are Unicode's extended grapheme clusters.
//! - *Words* are as recorded from Chromium. A run of letters, digits and `_`
//!   is a word. A run of white space is not. Every other character is a word
//!   of its own. The whole of a password counts as one word.
//! - *Paragraphs* are the parts between line breaks.

/// The number of UTF-16 code units of `text`.
pub(crate) fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// The boundaries of the graphemes of `text`, with its start and its end.
/// They come from the same data that parley shapes with.
fn graphemes(text: &str) -> Vec<usize> {
    icu_segmenter::GraphemeClusterSegmenter::new()
        .segment_str(text)
        .collect()
}

/// The grapheme boundary after `at` in `text`, or its end.
pub(super) fn next_grapheme(text: &str, at: usize) -> usize {
    let bounds = graphemes(text);
    bounds[bounds.partition_point(|&bound| bound <= at)..]
        .first()
        .copied()
        .unwrap_or(text.len())
}

/// The grapheme boundary before `at` in `text`, or 0.
pub(super) fn previous_grapheme(text: &str, at: usize) -> usize {
    let bounds = graphemes(text);
    bounds[..bounds.partition_point(|&bound| bound < at)]
        .last()
        .copied()
        .unwrap_or(0)
}

/// What a grapheme is to the moves by word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    LineBreak,
    /// A letter, a digit or `_`.
    Word,
    Other,
}

impl Class {
    /// The class of a grapheme, which its first character decides.
    fn of(grapheme: &str) -> Class {
        match grapheme.chars().next() {
            Some('\n') => Class::LineBreak,
            Some(char) if char.is_whitespace() => Class::Space,
            Some(char) if char.is_alphanumeric() || char == '_' => Class::Word,
            _ => Class::Other,
        }
    }
}

/// Where Control+Left moves from `at`: to the start of the word before it.
///
/// With only white space before `at` on its line, the move stops at the start
/// of the line, unless nothing follows there.
pub(super) fn previous_word(text: &str, at: usize, password: bool) -> usize {
    if password {
        return 0;
    }
    let bounds = graphemes(text);
    // The class of the grapheme that ends at the boundary `index`.
    let before =
        |index: usize| (index > 0).then(|| Class::of(&text[bounds[index - 1]..bounds[index]]));
    let mut index = bounds.partition_point(|&bound| bound < at.min(text.len()));
    while before(index) == Some(Class::Space) {
        index -= 1;
    }
    match before(index) {
        Some(Class::LineBreak)
            if bounds[index] < text.len() && !text[bounds[index]..].starts_with('\n') =>
        {
            bounds[index]
        }
        Some(Class::Word) => {
            while before(index) == Some(Class::Word) {
                index -= 1;
            }
            bounds[index]
        }
        Some(_) => bounds[index - 1],
        None => 0,
    }
}

/// Where Control+Right moves from `at`: to the end of the word after it.
///
/// With only white space after `at` on its line, the move stops at the end of
/// the line. From there it goes to the start of the next line, or to the end
/// of its first word if the line starts with white space.
pub(super) fn next_word(text: &str, at: usize, password: bool) -> usize {
    if password {
        return text.len();
    }
    let bounds = graphemes(text);
    // The class of the grapheme that starts at the boundary `index`.
    let after = |index: usize| {
        (index + 1 < bounds.len()).then(|| Class::of(&text[bounds[index]..bounds[index + 1]]))
    };
    let mut index = bounds
        .partition_point(|&bound| bound <= at)
        .saturating_sub(1);
    if after(index) == Some(Class::LineBreak) {
        index += 1;
        if after(index) != Some(Class::Space) {
            return bounds[index];
        }
    }
    while after(index) == Some(Class::Space) {
        index += 1;
    }
    match after(index) {
        Some(Class::LineBreak) => bounds[index],
        Some(Class::Word) => {
            while after(index) == Some(Class::Word) {
                index += 1;
            }
            bounds[index]
        }
        Some(_) => bounds[index + 1],
        None => text.len(),
    }
}

/// The start and the end of what a double click at `at` selects: the grapheme
/// there, with its neighbors of the same kind if it is part of a word or
/// white space. In a password, it is everything.
pub(crate) fn word_at(value: &str, at: usize, password: bool) -> (usize, usize) {
    if password {
        return (0, value.len());
    }
    let bounds = graphemes(value);
    let Some(last) = bounds.len().checked_sub(2) else {
        return (0, 0);
    };
    let class = |index: usize| Class::of(&value[bounds[index]..bounds[index + 1]]);
    // The grapheme that holds `at`, or the last one at the end of the value.
    let mut start = bounds
        .partition_point(|&bound| bound <= at)
        .saturating_sub(1)
        .min(last);
    let mut end = start + 1;
    let clicked = class(start);
    if matches!(clicked, Class::Word | Class::Space) {
        while start > 0 && class(start - 1) == clicked {
            start -= 1;
        }
        while end <= last && class(end) == clicked {
            end += 1;
        }
    }
    (bounds[start], bounds[end])
}

/// The start and the end of the paragraph at `at`, without its line break.
pub(crate) fn paragraph_bounds(value: &str, at: usize) -> (usize, usize) {
    let start = value[..at].rfind('\n').map_or(0, |found| found + 1);
    let end = value[at..]
        .find('\n')
        .map_or(value.len(), |found| at + found);
    (start, end)
}

/// The start and the end of what a triple click at `at` selects: the
/// paragraph with its line break.
pub(crate) fn paragraph_at(value: &str, at: usize) -> (usize, usize) {
    // Recorded from Chromium: a click on an empty last line selects the line
    // before it.
    let at = if at == value.len() && value.ends_with('\n') {
        at - 1
    } else {
        at
    };
    let (start, end) = paragraph_bounds(value, at);
    (start, value.len().min(end + 1))
}

/// The place in the paragraph below, or above if not `down`, that is as many
/// graphemes from its start as `at` is in its own. `None` if there is no such
/// paragraph.
pub(crate) fn adjacent_paragraph(value: &str, at: usize, down: bool) -> Option<usize> {
    let (start, end) = paragraph_bounds(value, at);
    let next = if down {
        (end < value.len()).then_some(end + 1)?
    } else {
        start.checked_sub(1)?
    };
    let column = graphemes(&value[start..at]).len().saturating_sub(1);
    let (start, end) = paragraph_bounds(value, next);
    Some(
        graphemes(&value[start..end])
            .get(column)
            .map_or(end, |bound| start + bound),
    )
}
