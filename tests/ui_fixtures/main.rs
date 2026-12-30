//! Compares this crate with what Chromium made of the cases in
//! `tests/ui/cases`. No browser runs: `tools/ui-fixtures` recorded it.
//!
//! | Module | What it compares |
//! | --- | --- |
//! | `tree` | the parsed tree |
//! | `selectors` | the elements that selectors match |
//! | `styles` | computed values |
//! | `boxes` | border boxes and line boxes |
//! | `points` | the elements at a point, and scroll offsets |
//! | `replay` | events, states and values after each step of input |
//!
//! | Module | What it checks |
//! | --- | --- |
//! | `case_files`, `picture_files` | that the files of the cases are complete |
//! | `fixture_format`, `exceptions` | the shared code that reads fixtures and exceptions |
//!
//! Pictures are compared in `src/render/gpu/tests/pictures.rs`.

mod boxes;
mod case_files;
mod exceptions;
mod fixture_format;
mod nodes;
mod picture_files;
mod points;
mod replay;
mod report;
mod scratch;
mod selectors;
mod styles;
mod tree;
#[path = "../ui_common/mod.rs"]
mod ui_common;
