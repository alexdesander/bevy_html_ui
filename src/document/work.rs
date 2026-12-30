//! Counters of what the updates of a document did.

/// Counts the work that a document did.
///
/// The counters only grow. Tests compare them to check that an update left
/// out what it did not have to do.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
#[non_exhaustive]
pub struct Work {
    /// Elements whose style was computed.
    pub styled: u64,
    /// Boxes built.
    pub boxed: u64,
    /// Boxes whose layout was computed rather than taken from the cache.
    pub laid_out: u64,
    /// Inline roots whose text was shaped.
    pub shaped: u64,
    /// Inline roots whose lines were broken.
    pub broken: u64,
    /// Display lists built, whole or in part.
    pub painted: u64,
    /// Bindings evaluated. The lists of `data-for` and the conditions of
    /// `data-if` count too.
    pub evaluated: u64,
    /// Display lists in which a scroll moved only the transforms.
    pub scrolled: u64,
    /// Samples of the animations of an element or pseudo-element.
    pub animated: u64,
    /// Display lists in which only the text caret blinked.
    pub blinked: u64,
}

/// The work done between two readings of the counters.
impl std::ops::Sub for Work {
    type Output = Work;

    fn sub(self, earlier: Work) -> Work {
        Work {
            styled: self.styled - earlier.styled,
            boxed: self.boxed - earlier.boxed,
            laid_out: self.laid_out - earlier.laid_out,
            shaped: self.shaped - earlier.shaped,
            broken: self.broken - earlier.broken,
            painted: self.painted - earlier.painted,
            evaluated: self.evaluated - earlier.evaluated,
            scrolled: self.scrolled - earlier.scrolled,
            animated: self.animated - earlier.animated,
            blinked: self.blinked - earlier.blinked,
        }
    }
}
