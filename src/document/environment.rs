//! What the owner of a [`Document`](super::Document) gives it from outside:
//! the area it is shown in, the time, the fonts and a thread pool.

use std::time::Duration;

/// The area that a document is laid out in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Viewport {
    /// The width in CSS px.
    pub width: f32,
    /// The height in CSS px.
    pub height: f32,
    /// Physical pixels per CSS px.
    pub scale: f32,
}

/// The time of a document, as its owner gives it to
/// [`set_clock`](super::Document::set_clock).
///
/// Both clocks only move forward.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Clock {
    /// The document's own time, which animations and transitions follow. The
    /// owner may run it slower or faster than real time, or pause it.
    pub scene: Duration,
    /// Real time, which smooth scrolling and the caret of a focused text
    /// field follow.
    pub real: Duration,
}

/// The fonts that text is shaped with.
pub struct FontEnv<'a> {
    /// The fonts.
    pub fonts: &'a mut parley::FontContext,
    /// The memory that parley reuses from one layout to the next.
    pub layout: &'a mut parley::LayoutContext<u32>,
    /// Changes whenever the set of fonts does. A document that sees a new
    /// generation shapes all its text again.
    pub generation: u64,
    /// The first family to try after the ones that the style names. Empty for
    /// none.
    pub default_family: &'a str,
    /// The active language, and the fallback families of each language.
    pub languages: &'a crate::translation::LanguageFonts,
}

/// A pool of threads that shapes independent pieces of text at the same time.
pub trait Parallel: Send + Sync {
    /// The number of workers, at least one.
    fn workers(&self) -> usize;

    /// Calls `work(item, worker)` once per item in `0..count`, and waits for
    /// all calls to finish.
    ///
    /// Each worker index is below [`workers`](Self::workers), and at most one
    /// call at a time uses it.
    fn for_each(&self, count: usize, work: &(dyn Fn(usize, usize) + Sync));
}
