//! Benchmarks with fixed limits, and the documents that they measure.
//!
//! | File | Measures |
//! | --- | --- |
//! | `text` | Building a document of 1,000 elements, one changed text, a resize, encoding |
//! | `hover` | The pointer moving from one element to the next |
//! | `text_field` | Typing a character, and the blinking caret |
//! | `scroll` | A scroll step, and a frame of a smooth scroll |
//! | `slider` | Dragging a range slider, also with a two-way binding |
//! | `picker` | Opening the picker of a `<select>` |
//! | `hud` | A frame of a game's HUD in which ten values change |
//! | `motion` | Frames of animations and transitions |
//!
//! All limits are in `limits`. They are for a release build on an otherwise
//! idle machine. A benchmark prints what it measured and fails above a limit:
//!
//! ```text
//! cargo test --release --lib -- --ignored --nocapture --test-threads=1 meets_the_performance_targets
//! ```
//!
//! With `--no-default-features`, the benchmarks end at the display list. With
//! the plugin, most of them also include its encoding for the GPU.

#[cfg(test)]
mod documents;
#[cfg(test)]
mod hover;
#[cfg(test)]
mod hud;
mod hud_document;
#[cfg(test)]
mod limits;
#[cfg(test)]
mod measure;
#[cfg(test)]
mod motion;
#[cfg(test)]
mod picker;
#[cfg(test)]
mod scroll;
#[cfg(test)]
mod slider;
#[cfg(test)]
mod text;
#[cfg(test)]
mod text_field;

#[cfg(test)]
pub(crate) use documents::box_benchmark;
pub(crate) use hud_document::{HudSources, hud_document};

use crate::Viewport;

/// The viewport of the benchmarks.
const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
    scale: 1.0,
};
