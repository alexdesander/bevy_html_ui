//! Resolves [Fluent](https://projectfluent.org) messages to text.
//!
//! This is a modified copy of [fluent-bundle] 0.16.0, © Mozilla, used under the
//! [MIT license](https://github.com/projectfluent/fluent-rs/blob/main/fluent-bundle/LICENSE-MIT)
//! in the file `LICENSE-MIT` beside this one. `PATCH.md` lists the changes.
//! `crate::translation` is what games use.
//!
//! - [`FluentResource`]: a parsed Fluent file
//! - [`FluentBundle`]: the messages of some files in one language
//! - [`FluentArgs`]: the values that a message is formatted with
//!
//! [fluent-bundle]: https://crates.io/crates/fluent-bundle/0.16.0

mod args;
mod bundle;
mod entry;
mod errors;
mod message;
mod resolver;
mod resource;
mod types;

pub use args::FluentArgs;
pub use bundle::FluentBundle;
pub use errors::FluentError;
pub use resource::FluentResource;
pub use types::FluentValue;
