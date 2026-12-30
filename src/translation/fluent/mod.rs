//! Translations of a game's texts in [Fluent](https://projectfluent.org)
//! files.
//!
//! A game declares its [`Languages`] and the names of its Fluent files. A
//! [`Catalog`] holds the messages of these files and formats them by ID, with
//! named arguments in [`Args`]. If the active language lacks a message, the
//! catalog takes it from a parent language or from the source language.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `languages` | all languages and files of a game |
//! | `negotiate` | the best match for the languages of the system |
//! | `catalog` | loaded messages and formatting |
//! | `number` | numbers in messages, and the function `NUMBER` |
//! | `pseudo` | the made-up language that shows untranslated texts |
//! | `check` | a test for the translation files of a game |
//! | `plugin` | loading and switching languages in a Bevy app |

mod catalog;
#[cfg(not(target_arch = "wasm32"))]
mod check;
mod languages;
mod negotiate;
mod number;
#[cfg(feature = "plugin")]
mod plugin;
mod pseudo;
#[cfg(test)]
mod tests;

pub use catalog::{Catalog, ParseError};
#[cfg(not(target_arch = "wasm32"))]
pub use check::{Entry, FileProblem, ReferenceProblem, Report, VariableProblem, check};
pub use languages::{ConfigError, Languages, UnknownLanguage};
pub use negotiate::negotiate;
#[cfg(feature = "plugin")]
pub use plugin::{SetLanguageError, TranslationPlugin, Translations};
pub use pseudo::PSEUDO;

use super::{ArgValue, Args, Language, LanguageSpec};
