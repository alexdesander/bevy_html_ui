//! Text input: input methods, and in a browser the hidden text field.
//!
//! [`TextTarget`] describes the focused text field while it can take text. The
//! window's input method, or the browser's text field, follows it. What they
//! write comes back as [`TextMessage`]s in the input queue.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `target` | the focused text field, and where its caret is in the window |
//! | `window` | switching the input method on and off, and moving it to the caret |
//! | `deliver` | handing what was written to the document |

mod deliver;
mod target;
mod window;

pub(super) use deliver::{deliver, native};
pub(in crate::plugin) use target::TextTarget;
pub(super) use target::update;
pub(super) use window::maintain;
pub(in crate::plugin) use window::{Settings, apply};

use crate::NodeId;
use bevy_ecs::prelude::*;
use smol_str::SmolStr;

/// One time that a text field had focus: the document, the field, and
/// [`ImeField::generation`](crate::ImeField::generation).
pub(in crate::plugin) type Session = (Entity, NodeId, u64);

/// What an input method or the browser's text field does to the focused field.
#[derive(Debug)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "The browser input queue also accepts edits unavailable from native IME events"
    )
)]
pub(in crate::plugin) enum TextMessage {
    /// Typed text.
    Text(SmolStr),
    /// The text of a composition as it is at this time, and the byte range of its
    /// cursor.
    Preedit {
        text: SmolStr,
        cursor: Option<(usize, usize)>,
    },
    /// The final text of a composition.
    Commit(SmolStr),
    /// Deletes text around the caret, in bytes.
    DeleteSurrounding {
        before: usize,
        after: usize,
    },
    /// Selects from one position to another, in UTF-16 units.
    SetSelection(usize, usize),
    Paste(String),
    /// Deletes the selection, which the browser has copied.
    #[cfg(target_arch = "wasm32")]
    Cut,
    /// The input method was switched off.
    Disabled,
}
