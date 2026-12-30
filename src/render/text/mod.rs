//! Text: which glyphs a frame draws, and where.
//!
//! The encoder turns each run of a laid out text into [`GlyphInstance`]s with
//! [`emit::push_run`]. The [`GlyphCache`] prepares every glyph the first time
//! that it is needed, with the functions of [`glyph`](super::glyph), and
//! keeps it.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `cache` | every prepared glyph, and the blobs and bitmaps for the shader |
//! | `emit` | glyph runs and rectangles to instances |
//! | `records` | the instances and blocks as the shader reads them |

mod cache;
pub(crate) mod emit;
mod records;

pub(crate) use cache::GlyphCache;
pub(crate) use records::{BlockRecord, GlyphInstance, NO_CLIP};

/// The largest size, in pixels per em, at which outlines are hinted.
pub(crate) const MAX_HINTED_SIZE: u8 = 48;
