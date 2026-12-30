//! The undo history of a text field.
//!
//! An edit either joins the open undo step or opens a new one. These are the
//! rules, as recorded from Chromium:
//!
//! - Typed text joins any open step. It closes the step when it is the first
//!   character after a line break that ended the value.
//! - Backspace joins a step that began with Backspace, and Delete one that
//!   began with Delete.
//! - A paste, a cut and a delete by word are steps of their own.
//! - A move of the caret, a selection, a change of focus, undo and redo
//!   close the open step.
//!
//! One rule is not Chromium's: a pause of [`UNDO_PAUSE`] closes the open step
//! too.

use std::time::Duration;

use parley::Affinity;

use crate::limits::MAX_UNDO_STEPS;

/// How long a pause between two edits closes the open undo step.
const UNDO_PAUSE: Duration = Duration::from_secs(1);

/// How an edit joins the undo history.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Group {
    /// Typed text.
    Typing,
    /// Backspace by a grapheme.
    Back,
    /// Delete by a grapheme.
    Forward,
    /// A step of its own: a paste, a cut or a delete by word.
    Alone,
}

/// A selection that knows which of its ends the caret is at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Selection {
    pub(crate) caret: usize,
    pub(crate) anchor: usize,
    pub(crate) affinity: Affinity,
}

/// The undo and redo steps of a text field.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// How the open step began. It is the last one of `undo`.
    open: Option<Group>,
    /// When the last edit was made.
    edited_at: Duration,
    /// Whether steps were dropped at the limit since the history was
    /// cleared. This is reported only once.
    dropped: bool,
}

/// One undo step.
#[derive(Clone, PartialEq, Debug)]
struct Step {
    change: Change,
    before: Selection,
    after: Selection,
}

impl History {
    /// Closes the open step, so that the next edit opens a new one.
    pub(crate) fn close(&mut self) {
        self.open = None;
    }

    /// Forgets every step.
    pub(crate) fn clear(&mut self) {
        *self = History::default();
    }

    /// Records an edit of `group` at the time `now`. It turned the value
    /// `before` into `after`, and the selection `selection` into `result`.
    ///
    /// Returns whether a step was dropped at [`MAX_UNDO_STEPS`] for the first
    /// time since the history was cleared.
    pub(crate) fn record(
        &mut self,
        before: &str,
        after: &str,
        selection: Selection,
        result: Selection,
        group: Group,
        now: Duration,
    ) -> bool {
        let paused = now.saturating_sub(self.edited_at) >= UNDO_PAUSE;
        self.edited_at = now;
        self.redo.clear();
        if !paused
            && self.joins_open_step(group)
            && let Some(step) = self.undo.last_mut()
            && let Some(start) = step.change.undone(before)
        {
            step.change = Change::between(&start, after);
            step.after = result;
            if group == Group::Typing && starts_last_line(before, after) {
                self.close();
            }
            return false;
        }
        self.undo.push(Step {
            change: Change::between(before, after),
            before: selection,
            after: result,
        });
        self.open = (group != Group::Alone).then_some(group);
        if self.undo.len() > MAX_UNDO_STEPS {
            self.undo.remove(0);
            return !std::mem::replace(&mut self.dropped, true);
        }
        false
    }

    fn joins_open_step(&self, group: Group) -> bool {
        match (self.open, group) {
            (Some(_), Group::Typing) => true,
            (Some(open), Group::Back | Group::Forward) => open == group,
            _ => false,
        }
    }

    /// Undoes the last step. Returns the value and the selection before it,
    /// or `None` if there is no step. A step that does not fit `value` clears
    /// the history.
    pub(super) fn undo(&mut self, value: &str) -> Option<(String, Selection)> {
        self.close();
        let step = self.undo.pop()?;
        let Some(old) = step.change.undone(value) else {
            self.clear();
            return None;
        };
        let selection = step.before;
        self.redo.push(step);
        Some((old, selection))
    }

    /// Redoes the step that was undone last. Returns the value and the
    /// selection after it, as [`undo`](Self::undo) those before it.
    pub(super) fn redo(&mut self, value: &str) -> Option<(String, Selection)> {
        self.close();
        let step = self.redo.pop()?;
        let Some(new) = step.change.redone(value) else {
            self.clear();
            return None;
        };
        let selection = step.after;
        self.undo.push(step);
        Some((new, selection))
    }
}

/// Whether an edit from `before` to `after` typed the first characters of a
/// new last line.
fn starts_last_line(before: &str, after: &str) -> bool {
    before.ends_with('\n')
        && after
            .strip_prefix(before)
            .is_some_and(|typed| !typed.ends_with('\n'))
}

/// A change of a value: at the byte `at`, `removed` was replaced by
/// `inserted`.
#[derive(Clone, PartialEq, Debug)]
struct Change {
    at: usize,
    removed: String,
    inserted: String,
}

impl Change {
    /// The change from `old` to `new`: what lies between their common start
    /// and their common end.
    fn between(old: &str, new: &str) -> Change {
        let start = old
            .char_indices()
            .zip(new.chars())
            .find(|((_, a), b)| a != b)
            .map_or(old.len().min(new.len()), |((at, _), _)| at);
        // The common end must not reach into the common start of the shorter
        // value, as it could for `aa` and `aaa`.
        let room = old.len().min(new.len()) - start;
        let end = old[start..]
            .chars()
            .rev()
            .zip(new[start..].chars().rev())
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .scan(0, |sum, length| {
                *sum += length;
                Some(*sum)
            })
            .take_while(|&sum| sum <= room)
            .last()
            .unwrap_or(0);
        Change {
            at: start,
            removed: old[start..old.len() - end].to_owned(),
            inserted: new[start..new.len() - end].to_owned(),
        }
    }

    /// The value before the change, from `value` after it. `None` if `value`
    /// does not hold what the change inserted.
    fn undone(&self, value: &str) -> Option<String> {
        replace_at(value, self.at, &self.inserted, &self.removed)
    }

    /// The value after the change, from `value` before it. `None` if `value`
    /// does not hold what the change removed.
    fn redone(&self, value: &str) -> Option<String> {
        replace_at(value, self.at, &self.removed, &self.inserted)
    }
}

/// `value` with `new` in place of `old` at the byte `at`, or `None` if `old`
/// is not there.
fn replace_at(value: &str, at: usize, old: &str, new: &str) -> Option<String> {
    let end = at.checked_add(old.len())?;
    (value.get(at..end)? == old).then(|| format!("{}{new}{}", &value[..at], &value[end..]))
}
