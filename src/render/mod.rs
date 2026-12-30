//! From the display list of a document to pixels. Nothing here knows about the
//! app: the plugin decides which documents are drawn, and when.
//!
//! ```text
//! DisplayList ──encode──▶ Encoded ──gpu──▶ texture of the document ──gpu──▶ panel
//!                 ▲
//!               text ◀── glyph
//! ```
//!
//! 1. [`encode`] turns the items of a display list into arrays of instances
//!    and tables, and into batches that keep the painting order.
//! 2. For text it takes glyphs from the cache in [`text`]. [`glyph`] prepares
//!    a glyph the first time that it is used.
//! 3. [`gpu`] uploads the arrays and draws the batches.
//!
//! After a change of the document, each step does only what changed: a few
//! items are encoded again, a few entries are uploaded, and the document is
//! drawn again as a whole. The documentation of [`encode`] describes the
//! arrays.
//!
//! | Module | What it does |
//! | --- | --- |
//! | [`encode`] | encodes display lists |
//! | [`text`] | caches prepared glyphs, and places them |
//! | [`glyph`] | prepares outlines, color glyphs and bitmap glyphs |
//! | [`gpu`] | uploads and draws |
//! | [`image`] | decodes image files and makes their mip levels |
//! | [`png`] | decodes PNG files |
//! | `testing` | draws documents in tests, without an app |
//!
//! The shaders are in `shaders/`:
//!
//! | File | What it draws |
//! | --- | --- |
//! | `common.wgsl` | nothing alone, it is a part of the next two |
//! | `ui.wgsl` | quads |
//! | `text.wgsl` with `slug.wgsl` | glyphs |
//! | `resolve.wgsl` | panels |

pub(crate) mod encode;
pub(crate) mod glyph;
pub(crate) mod gpu;
pub(crate) mod image;
#[doc(hidden)]
pub(crate) mod png;
pub(crate) mod text;

#[cfg(any(test, feature = "__testing"))]
#[doc(hidden)]
pub mod testing;
