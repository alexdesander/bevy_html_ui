//! Places in a source file and the messages attached to them.

use std::fmt;

use super::limits::MAX_DIAGNOSTICS;

/// A place in a source file: 1-based line and column, the column counted in
/// characters. A line ends at a line feed, at a carriage return or at the two
/// together; a tab is one column, and a byte order mark at the start of the
/// file is none.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Location {
    /// The line, from 1.
    pub line: u32,
    /// The column in characters, from 1.
    pub column: u32,
}

impl Location {
    /// The start of a file. A text without a file of its own, such as an
    /// attribute set from Rust, is located from here too.
    pub(crate) const START: Location = Location { line: 1, column: 1 };
}

impl fmt::Display for Location {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}:{}", self.line, self.column)
    }
}

/// A problem in a source file that did not stop it from being used, such as
/// a skipped element.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Diagnostic {
    /// Where the problem is.
    pub location: Location,
    /// What it is.
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}: {}", self.location, self.message)
    }
}

/// Diagnostics bounded by [`MAX_DIAGNOSTICS`]: once that many are kept, the
/// last one says that further ones were left out.
#[derive(Default)]
pub(crate) struct Diagnostics {
    list: Vec<Diagnostic>,
    left_out: bool,
}

impl Diagnostics {
    pub(crate) fn push(&mut self, location: Location, message: &str) {
        if self.list.len() < MAX_DIAGNOSTICS {
            let message = message.to_owned();
            self.list.push(Diagnostic { location, message });
        } else if !self.left_out {
            // The notice takes the last slot only once a diagnostic is really dropped.
            self.left_out = true;
            self.list[MAX_DIAGNOSTICS - 1].message =
                format!("more than {MAX_DIAGNOSTICS} warnings: further ones are left out");
        }
    }

    pub(crate) fn into_vec(self) -> Vec<Diagnostic> {
        self.list
    }
}

#[cfg(test)]
thread_local! {
    /// The bytes the [`Locator`]s of this thread have walked, for tests that
    /// a parser asks for its locations in increasing order.
    pub(crate) static LOCATOR_BYTES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The length of the byte order mark that starts `source`, if any.
pub(crate) fn bom(source: &str) -> usize {
    if source.starts_with('\u{FEFF}') { 3 } else { 0 }
}

/// Turns byte offsets into locations, cheaply when asked in increasing
/// order: an offset before the last one asked makes it walk the source from
/// its start again.
pub(crate) struct Locator<'a> {
    source: &'a str,
    offset: usize,
    line: u32,
    column: u32,
}

impl<'a> Locator<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self {
            source,
            // Editors do not show a byte order mark, so columns start after it.
            offset: bom(source),
            line: 1,
            column: 1,
        }
    }

    pub(crate) fn at(&mut self, offset: usize) -> Location {
        let offset = offset.clamp(bom(self.source), self.source.len());
        if offset < self.offset {
            *self = Self::new(self.source);
        }
        let bytes = self.source.as_bytes();
        for (index, char) in self.source[self.offset..offset].char_indices() {
            let crlf = char == '\r' && bytes.get(self.offset + index + 1) == Some(&b'\n');
            if (char == '\n' || char == '\r') && !crlf {
                self.line = self.line.saturating_add(1);
                self.column = 1;
            } else if !crlf {
                self.column = self.column.saturating_add(1);
            }
        }
        #[cfg(test)]
        LOCATOR_BYTES.with(|bytes| bytes.set(bytes.get() + offset - self.offset));
        self.offset = offset;
        Location {
            line: self.line,
            column: self.column,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations_count_lines_and_characters() {
        let source = "\u{FEFF}a\tb\r\nçd\re\n";
        let mut locator = Locator::new(source);
        let mut at = |offset: usize| {
            let Location { line, column } = locator.at(offset);
            (line, column)
        };
        // The byte order mark, `a`, the tab and `b`.
        assert_eq!(
            [at(0), at(3), at(4), at(5)],
            [(1, 1), (1, 1), (1, 2), (1, 3)]
        );
        // The carriage return and the line feed of one line break.
        assert_eq!([at(6), at(7)], [(1, 4), (1, 4)]);
        // `ç` is two bytes and one column; a carriage return alone ends a line.
        assert_eq!(
            [at(8), at(10), at(11), at(12)],
            [(2, 1), (2, 2), (2, 3), (3, 1)]
        );
        assert_eq!([at(13), at(14), at(usize::MAX)], [(3, 2), (4, 1), (4, 1)]);
        // An earlier offset is found again from the start.
        assert_eq!([at(5), at(12)], [(1, 3), (3, 1)]);
    }
}
