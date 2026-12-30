//! What the UI tests and the recorder share, so that the recorder writes what
//! the tests read.
//!
//! | Module | What it holds |
//! | --- | --- |
//! | `files` | the files of the test cases: where they are, and their formats |
//! | `documents` | a case as a styled document, with its sheets and images |
//! | `fonts` | the font that cases are laid out with |
//! | `exceptions` | differences, and the exceptions that excuse them |
//!
//! Three packages include this by path: the test target `ui_fixtures`, the
//! crate itself in `src/render/testing/`, and the recorder
//! `tools/ui-fixtures`, which takes only `files`. So the code names the crate
//! `bevy_html_ui`, never `crate`.

mod documents;
mod exceptions;
mod files;
mod fonts;

pub use documents::*;
pub use exceptions::*;
pub use files::*;
pub use fonts::*;
