//! The limits of the benchmarks.
//!
//! Each is for a median. If a limit includes the encoding for the GPU, it does
//! so only with the plugin.

use std::time::Duration;

const fn micros(micros: u64) -> Duration {
    Duration::from_micros(micros)
}

/// Building the text document, from its HTML and CSS to the display list, with
/// the plugin's thread pool.
#[cfg(feature = "plugin")]
pub(super) const SOURCE_TO_LIST: Duration = Duration::from_millis(4);
/// The same on one thread. Without the plugin there is no thread pool.
#[cfg(not(feature = "plugin"))]
pub(super) const SOURCE_TO_LIST: Duration = Duration::from_millis(8);

/// Encoding the whole text document for the GPU. The measured time was
/// 520 µs, and the limit adds 10 %.
#[cfg(feature = "plugin")]
pub(super) const ENCODE: Duration = micros(572);

/// An update without a change.
pub(super) const UNCHANGED: Duration = micros(1);

/// One changed bound text, up to the display list.
pub(super) const TEXT_CHANGE: Duration = micros(50);
/// One changed bound text, up to its encoding.
#[cfg(feature = "plugin")]
pub(super) const ENCODED_TEXT_CHANGE: Duration = micros(100);

/// A hit test in an unchanged document.
pub(super) const STILL_HIT_TEST: Duration = micros(2);
/// The pointer moving from one element to its sibling, up to the display list.
pub(super) const HOVER_CHANGE: Duration = micros(100);
/// The pointer moving inside one element, which changes nothing.
pub(super) const STILL_MOVE: Duration = micros(2);

/// Typing or deleting one character, up to the display list.
pub(super) const TYPE_CHARACTER: Duration = micros(50);
/// The caret showing or hiding, up to the display list.
pub(super) const CARET_BLINK: Duration = micros(10);

/// One scroll step, or one frame of a smooth scroll, of 1,000 elements, up to
/// the encoding.
pub(super) const SCROLL_STEP: Duration = micros(50);

/// One step of dragging a range slider, up to the encoding.
pub(super) const SLIDER_STEP: Duration = micros(50);
/// The same with a two-way binding: the write into the data and the reading of
/// the bindings are included.
pub(super) const BOUND_SLIDER_STEP: Duration = micros(100);

/// Opening the picker of a select with 20 options, up to the display list.
pub(super) const PICKER_OPEN: Duration = micros(300);

/// A frame of the HUD with ten changed values, from the bindings to the
/// encoding.
pub(super) const HUD_FRAME: Duration = micros(40);

/// A frame in which one element animates its transform or opacity, up to the
/// encoding.
pub(super) const ONE_MOVING: Duration = micros(30);
/// A frame in which 100 elements animate their transforms.
pub(super) const HUNDRED_MOVING: Duration = micros(150);
/// A frame in which one element animates a color.
pub(super) const ONE_COLOR: Duration = micros(40);
/// A frame in which one flex item animates its width.
pub(super) const ONE_WIDTH: Duration = micros(100);
