//! Text input in a browser.
//!
//! A browser gives text, compositions and the clipboard only to a text field of
//! the page. So a hidden one beside the canvas has the page's focus while a text
//! field of a document has focus. It has the same text and selection, and its
//! events become [`Step`]s of the input queue. For the page, the canvas and its
//! hidden fields share one focus.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `bridge` | [`Bridge`]: what the input systems ask, and setting up the page |
//! | `fields` | the hidden text fields |
//! | `events` | what the events of the page do |
//! | `keys` | keys, and edits before the browser makes them |
//! | `sync` | the system that makes the hidden field follow the document |
//!
//! [`Step`]: super::input::Step

mod bridge;
mod events;
mod fields;
mod keys;
mod sync;

pub(super) use bridge::Bridge;

use super::input::text_input;
use bevy::app::{App, Last};
use bevy_ecs::prelude::*;

pub(super) fn install(app: &mut App) {
    app.init_non_send::<Bridge>()
        .add_systems(Last, sync::sync.after(text_input::apply));
}
