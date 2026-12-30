//! What the tests of all glyph modules share, and the tests of the small ones.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `fonts` | the test fonts, their glyphs and original outlines |
//! | `fixtures` | fonts and PNG files made byte by byte |
//! | `blobs` | building, reading and comparing blobs |
//! | `data`, `bands`, `hint` | tests of the modules of that name |
//! | `timing` | how long preparing glyphs takes |

mod bands;
mod blobs;
mod data;
mod fixtures;
mod fonts;
mod hint;
mod timing;

pub(crate) use blobs::*;
pub(crate) use fixtures::*;
pub(crate) use fonts::*;
