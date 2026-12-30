//! What typing and the editing keys do to a text field, as Chromium does it
//! on Linux.
//!
//! An [`Editor`] holds the caret and the selection of a field, and its undo
//! [`History`]. The value itself is not in it: every method takes the value,
//! and an edit returns the new one.
//!
//! - The caret and the anchor are byte offsets into the value, always on a
//!   character boundary. The selection lies between them.
//! - A move collapses the selection. With Shift it extends the selection: the
//!   anchor stays, and the caret moves from where it is.
//! - Typing or deleting replaces a selection.
//! - Backspace and Delete remove the grapheme before or after the caret. With
//!   Control they remove as far as Control+Left or Control+Right moves.
//! - Typed text loses its control characters. It is cut where the value would
//!   pass `maxlength`, in UTF-16 code units, or [`MAX_FIELD_VALUE`].
//!
//! `text_units` tells what graphemes, words and paragraphs are, and `history`
//! how edits are grouped into undo steps.

mod history;
#[cfg(test)]
mod tests;
mod text_units;

use std::{ops::Range, time::Duration};

use parley::Affinity;

use super::text_field::normalize_lines;
use crate::limits::MAX_FIELD_VALUE;
pub(crate) use history::{Group, History, Selection};
pub(crate) use text_units::{
    adjacent_paragraph, paragraph_at, paragraph_bounds, utf16_len, word_at,
};
use text_units::{next_grapheme, next_word, previous_grapheme, previous_word};

/// The editing state of a text field.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Editor {
    /// The byte offset of the caret in the value.
    pub(crate) caret: usize,
    /// The other end of the selection. It equals the caret where nothing is
    /// selected.
    pub(crate) anchor: usize,
    /// The side of a soft line wrap that the caret belongs to.
    pub(crate) affinity: Affinity,
    /// The horizontal position that moves up and down return to after a
    /// shorter line.
    pub(crate) goal_x: Option<f32>,
    /// When the caret last moved or the value was edited. The caret starts
    /// to blink anew from there.
    pub(crate) moved_at: Duration,
    /// The value when the field got the focus or was last committed, while
    /// it has the focus. A commit that finds another value fires `change`.
    pub(crate) committed: Option<String>,
    /// The byte range of the text that an input method is composing. The
    /// anchor and the caret then hold the range that its cursor covers.
    pub(crate) composition: Option<(usize, usize)>,
    /// Whether the input method hides its cursor. The caret is still at the
    /// end of the composition, which places the window of the input method.
    pub(crate) cursor_hidden: bool,
    /// The value and the selection before the composition began, and before
    /// the text around it that the input method deleted. Undo returns to
    /// them.
    before_composition: Option<(String, Selection)>,
    pub(crate) history: History,
}

/// How far a key moves the caret or deletes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum By {
    Grapheme,
    Word,
}

/// A move of the caret.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Move {
    Left(By),
    Right(By),
    /// To the start of the value.
    Home,
    /// To the end of the value.
    End,
    /// To a byte offset, on the given side of a soft line wrap.
    To(usize, Affinity),
}

impl Move {
    fn affinity(self) -> Affinity {
        match self {
            Move::End => Affinity::Upstream,
            Move::To(_, affinity) => affinity,
            Move::Left(_) | Move::Right(_) | Move::Home => Affinity::Downstream,
        }
    }
}

/// An edit of the value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Edit<'a> {
    /// Inserts text into a single line.
    Insert(&'a str),
    /// Inserts text into a textarea, which keeps its line breaks.
    Multiline(&'a str),
    /// Deletes the selection, or else what is before the caret, as Backspace
    /// does.
    Back(By),
    /// Deletes the selection, or else what is after the caret, as Delete
    /// does.
    Forward(By),
}

/// What an edit did.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Edited {
    /// The value did not change.
    Nothing,
    /// The new value.
    Changed(String),
    /// The new value, whose inserted text was cut at [`MAX_FIELD_VALUE`].
    Cut(String),
}

/// The selection and the caret.
impl Editor {
    /// The bounds of the selection, the start first.
    pub(crate) fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    /// The selection as an undo step keeps it.
    pub(crate) fn directed_selection(&self) -> Selection {
        Selection {
            caret: self.caret,
            anchor: self.anchor,
            affinity: self.affinity,
        }
    }

    fn restore_selection(&mut self, selection: Selection) {
        self.caret = selection.caret;
        self.anchor = selection.anchor;
        self.affinity = selection.affinity;
    }

    /// Brings the caret and the anchor into `value` and onto character
    /// boundaries.
    pub(crate) fn clamp(&mut self, value: &str) {
        self.caret = value.floor_char_boundary(self.caret);
        self.anchor = value.floor_char_boundary(self.anchor);
    }

    /// A copy with the caret and the anchor brought into `value`. It leaves
    /// out the history and the committed value, which are costly to copy.
    pub(crate) fn clamped(&self, value: &str) -> Editor {
        let mut editor = Editor {
            caret: self.caret,
            affinity: self.affinity,
            anchor: self.anchor,
            moved_at: self.moved_at,
            ..Editor::default()
        };
        editor.clamp(value);
        editor
    }

    /// Puts the caret at `at` with nothing selected.
    pub(crate) fn collapse(&mut self, at: usize) {
        self.goal_x = None;
        self.caret = at;
        self.anchor = at;
        self.affinity = Affinity::Downstream;
    }

    /// Selects from `start` to `end` in `value`, in UTF-16 code units, as
    /// `setSelectionRange` does. An offset past the end counts as the end,
    /// and a start after `end` as `end`. The caret goes to the end.
    pub(crate) fn select_range(&mut self, value: &str, start: usize, end: usize) {
        self.goal_x = None;
        self.history.close();
        let byte_offset = |units: usize| {
            let mut count = 0;
            for (at, char) in value.char_indices() {
                count += char.len_utf16();
                if count > units {
                    return at;
                }
            }
            value.len()
        };
        let end = byte_offset(end);
        self.anchor = byte_offset(start).min(end);
        self.caret = end;
        self.affinity = Affinity::Downstream;
    }

    /// Selects the whole of `value`.
    pub(crate) fn select_all(&mut self, value: &str) {
        self.goal_x = None;
        self.history.close();
        self.anchor = 0;
        self.caret = value.len();
        self.affinity = Affinity::Upstream;
    }

    /// Moves the caret in `value` and collapses the selection. The whole of
    /// a password counts as one word.
    pub(crate) fn move_caret(&mut self, value: &str, how: Move, password: bool) {
        // From a selection, a move by a grapheme goes to its edge.
        let (start, end) = self.selection();
        let how = match how {
            Move::Left(By::Grapheme) if start != end => Move::To(start, how.affinity()),
            Move::Right(By::Grapheme) if start != end => Move::To(end, how.affinity()),
            _ => how,
        };
        self.extend(value, how, password);
        self.anchor = self.caret;
    }

    /// Moves the caret in `value` and keeps the anchor, as a move with Shift
    /// does. The whole of a password counts as one word.
    pub(crate) fn extend(&mut self, value: &str, how: Move, password: bool) {
        self.history.close();
        self.clamp(value);
        self.goal_x = None;
        self.affinity = how.affinity();
        self.caret = match how {
            Move::Left(By::Grapheme) => previous_grapheme(value, self.caret),
            Move::Right(By::Grapheme) => next_grapheme(value, self.caret),
            Move::Left(By::Word) => previous_word(value, self.caret, password),
            Move::Right(By::Word) => next_word(value, self.caret, password),
            Move::Home => 0,
            Move::End => value.len(),
            Move::To(at, _) => value.floor_char_boundary(at),
        };
    }
}

/// Edits.
impl Editor {
    /// Applies `edit` to `value` and puts the caret after it. `max_length`
    /// bounds the value in UTF-16 code units when text is inserted. The
    /// whole of a password counts as one word.
    pub(crate) fn edit(
        &mut self,
        value: &str,
        edit: Edit,
        max_length: Option<usize>,
        password: bool,
    ) -> Edited {
        self.clamp(value);
        let (start, end) = self.selection();
        let mut inserted = Inserted::default();
        let replaced = match edit {
            Edit::Insert(text) | Edit::Multiline(text) => {
                let text = inserted_text(text, matches!(edit, Edit::Multiline(_)));
                // Enter and Tab come with a control character as their text,
                // which must not delete the selection.
                if text.is_empty() {
                    return Edited::Nothing;
                }
                inserted = Inserted::fitting(text, value, start..end, max_length);
                start..end
            }
            Edit::Back(_) | Edit::Forward(_) if start != end => start..end,
            // At the start of a line, Control+Backspace removes only the line
            // break, though Control+Left can move further.
            Edit::Back(By::Word) if !value[..start].ends_with('\n') => {
                previous_word(value, start, password)..end
            }
            Edit::Back(_) => previous_grapheme(value, start)..end,
            Edit::Forward(By::Word) => start..next_word(value, end, password),
            Edit::Forward(By::Grapheme) => start..next_grapheme(value, end),
        };
        let Inserted { text, cut } = inserted;
        if replaced.is_empty() && text.is_empty() {
            return if cut {
                Edited::Cut(value.to_owned())
            } else {
                Edited::Nothing
            };
        }
        let new = format!(
            "{}{text}{}",
            &value[..replaced.start],
            &value[replaced.end..]
        );
        self.collapse(replaced.start + text.len());
        if cut {
            Edited::Cut(new)
        } else {
            Edited::Changed(new)
        }
    }

    /// Undoes the last step and returns the value before it, with the
    /// selection of that time. `None` if there is no step, or if it does not
    /// fit `value`.
    pub(crate) fn undo(&mut self, value: &str) -> Option<String> {
        let (old, selection) = self.history.undo(value)?;
        self.restore_selection(selection);
        self.clamp(&old);
        Some(old)
    }

    /// Redoes the step that was undone last, as [`undo`](Self::undo).
    pub(crate) fn redo(&mut self, value: &str) -> Option<String> {
        let (new, selection) = self.history.redo(value)?;
        self.restore_selection(selection);
        self.clamp(&new);
        Some(new)
    }
}

/// Text from an input method.
impl Editor {
    /// Begins a composition in `value`.
    pub(crate) fn begin_composition(&mut self, value: String) {
        self.clamp(&value);
        self.before_composition = Some((value, self.directed_selection()));
    }

    /// Makes `text`, which was inserted at `start`, the composition.
    /// `cursor` is the range that the input method's cursor covers, in bytes
    /// from the start of `text`. `None` hides it.
    pub(crate) fn preedit(&mut self, start: usize, text: &str, cursor: Option<(usize, usize)>) {
        let end = start + text.len();
        self.composition = Some((start, end));
        self.cursor_hidden = cursor.is_none();
        self.affinity = Affinity::Downstream;
        let offset = |at| start + text.floor_char_boundary(at);
        (self.anchor, self.caret) =
            cursor.map_or((end, end), |(from, to)| (offset(from), offset(to)));
    }

    /// Ends the composition and records it as one undo step. `cancel` says
    /// that the input method took its text back.
    ///
    /// Returns whether an undo step was dropped, as [`History::record`]
    /// does.
    pub(crate) fn finish_composition(&mut self, value: &str, cancel: bool) -> bool {
        let (Some((start, end)), Some((before, mut selection))) =
            (self.composition.take(), self.before_composition.take())
        else {
            return false;
        };
        self.cursor_hidden = false;
        // In Chromium, undoing a canceled composition that left no change
        // selects the span it covered.
        if cancel && before == value && selection.caret == selection.anchor {
            selection = Selection {
                caret: end,
                anchor: start,
                affinity: Affinity::Downstream,
            };
        }
        self.history.record(
            &before,
            value,
            selection,
            self.directed_selection(),
            Group::Alone,
            self.moved_at,
        )
    }

    /// Deletes up to `before` bytes before the composition or selection and
    /// up to `after` bytes after it, but only whole characters. Returns the
    /// new value, or `None` if nothing was deleted.
    pub(crate) fn delete_surrounding(
        &mut self,
        value: &str,
        before: usize,
        after: usize,
    ) -> Option<String> {
        self.clamp(value);
        let (start, end) = self.composition.unwrap_or_else(|| self.selection());
        let left = value.ceil_char_boundary(start.saturating_sub(before));
        let right = value.floor_char_boundary(end.saturating_add(after));
        if left == start && right == end {
            return None;
        }
        let shift = start - left;
        self.anchor -= shift;
        self.caret -= shift;
        if self.composition.is_some() {
            self.composition = Some((left, end - shift));
        }
        Some(format!(
            "{}{}{}",
            &value[..left],
            &value[start..end],
            &value[right..]
        ))
    }
}

/// `text` as it goes into a value: without control characters, except for
/// the line breaks of a textarea.
///
/// The limits and the cursor offsets of an input method count these bytes.
pub(crate) fn inserted_text(text: &str, multiline: bool) -> String {
    if multiline {
        let mut text = normalize_lines(text);
        text.retain(|char| !char.is_control() || char == '\n');
        text
    } else {
        text.chars().filter(|char| !char.is_control()).collect()
    }
}

/// The text that an edit inserts.
#[derive(Default)]
struct Inserted {
    text: String,
    /// Whether text was cut off at [`MAX_FIELD_VALUE`].
    cut: bool,
}

impl Inserted {
    /// As much of `text` as fits into `value` in place of `replaced`.
    fn fitting(
        mut text: String,
        value: &str,
        replaced: Range<usize>,
        max_length: Option<usize>,
    ) -> Self {
        let (before, after) = (&value[..replaced.start], &value[replaced.end..]);
        let kept_units = utf16_len(before) + utf16_len(after);
        let kept_bytes = before.len() + after.len();
        let room = max_length.map_or(usize::MAX, |max| max.saturating_sub(kept_units));
        let mut units = 0;
        let mut length = 0;
        let mut cut = false;
        for char in text.chars() {
            units += char.len_utf16();
            if units > room {
                break;
            }
            if kept_bytes + length + char.len_utf8() > MAX_FIELD_VALUE {
                cut = true;
                break;
            }
            length += char.len_utf8();
        }
        text.truncate(length);
        Self { text, cut }
    }
}
