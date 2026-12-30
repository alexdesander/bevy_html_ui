//! What both groups of tests use.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `allocations` | counts the allocations of a system |
//! | `documents` | finds documents, and reads their state and that of the UI |
//! | `folder` | [`Folder`]: a temporary asset folder |
//! | `window_events` | builds and writes the messages of a window |

mod allocations;
mod documents;
mod folder;
mod window_events;

pub(crate) use allocations::allocations_of_five_runs;
pub(super) use documents::*;
pub(crate) use folder::Folder;
pub(super) use window_events::*;
