//! Tests of the plugin in an app.
//!
//! | Module | What it holds |
//! | --- | --- |
//! | `with_gpu` | tests that draw documents and read the pictures back |
//! | `without_gpu` | tests that send input to an app without a renderer |
//! | `support` | what both groups and the tests beside the code use |

mod support;
mod with_gpu;
mod without_gpu;

pub(super) use support::{Folder, allocations_of_five_runs};
pub(super) use with_gpu::Target;
