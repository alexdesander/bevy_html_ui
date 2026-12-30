//! What the tests without a GPU use.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `app` | builds an app, runs its frames, and records what the game sees |
//! | `documents` | spawns documents and panels |
//! | `input` | writes the messages of the window and the input of the game |
//! | `state` | reads the state of the UI and of documents |
//! | `clipboard` | [`SharedClipboard`]: a clipboard that the test can look into |

mod app;
mod clipboard;
mod documents;
mod input;
mod state;

pub(super) use crate::plugin::tests::support::*;
pub(super) use app::*;
pub(super) use clipboard::*;
pub(super) use documents::*;
pub(super) use input::*;
pub(super) use state::*;
