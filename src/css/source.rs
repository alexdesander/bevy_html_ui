//! The text that CSS is parsed from, and the diagnostics found in it.

use crate::{
    Diagnostic, Location,
    diagnostic::{Diagnostics, Locator},
    limits::{MAX_CSS_BYTES, MAX_DIAGNOSTICS},
};

/// The text CSS comes from. It turns byte offsets into locations in the
/// text's file and collects the diagnostics.
pub(super) struct Source<'a> {
    text: &'a str,
    locator: Locator<'a>,
    /// Where `text` starts in its file.
    start: Location,
    /// The diagnostics so far, each with the byte offset it is about. There
    /// is at most one more than [`MAX_DIAGNOSTICS`].
    warnings: Vec<(usize, String)>,
}

impl<'a> Source<'a> {
    /// `text` starts at `start` in its file.
    pub(super) fn new(text: &'a str, start: Location) -> Self {
        Self {
            text,
            locator: Locator::new(text),
            start,
            warnings: Vec::new(),
        }
    }

    /// The location of a byte offset. This is cheap only when offsets are
    /// asked for in increasing order, as with a [`Locator`].
    pub(super) fn location(&mut self, offset: usize) -> Location {
        let local = self.locator.at(offset);
        let column = if local.line == 1 {
            self.start.column.saturating_add(local.column - 1)
        } else {
            local.column
        };
        Location {
            line: self.start.line.saturating_add(local.line - 1),
            column,
        }
    }

    /// Records a diagnostic about the byte at `offset`.
    pub(super) fn warn(&mut self, offset: usize, message: &str) {
        // One past the limit makes `Diagnostics` say that some were left out.
        if self.warnings.len() <= MAX_DIAGNOSTICS {
            self.warnings.push((offset, message.to_owned()));
        }
    }

    /// The diagnostics in the order they were found.
    ///
    /// They are not found in source order: a rule that is left out is reported
    /// at its start, after the problems inside it. So they are located here,
    /// sorted, in one walk over the text.
    pub(super) fn into_diagnostics(mut self) -> Vec<Diagnostic> {
        let warnings = std::mem::take(&mut self.warnings);
        let mut order: Vec<usize> = (0..warnings.len()).collect();
        order.sort_by_key(|&index| warnings[index].0);
        let mut locations = vec![Location::START; warnings.len()];
        for index in order {
            locations[index] = self.location(warnings[index].0);
        }
        let mut diagnostics = Diagnostics::default();
        for ((_, message), location) in warnings.iter().zip(locations) {
            diagnostics.push(location, message);
        }
        diagnostics.into_vec()
    }

    /// The byte offset of `slice`, which a parser over this text returned.
    pub(super) fn offset_of(&self, slice: &str) -> usize {
        (slice.as_ptr() as usize).wrapping_sub(self.text.as_ptr() as usize)
    }
}

/// The message about CSS longer than [`MAX_CSS_BYTES`], which is not parsed.
pub(super) fn too_long() -> String {
    format!("CSS longer than {MAX_CSS_BYTES} bytes is ignored")
}
