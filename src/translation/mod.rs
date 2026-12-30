//! Texts in the player's language.
//!
//! `t()` in a document asks a [`Translator`], which can use any translation
//! library. The feature `fluent` has one for [Fluent](https://projectfluent.org)
//! files, a `Catalog`, and a `TranslationPlugin` that loads the files and
//! switches between languages.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `translator` | the trait that `t()` calls, and the resource for it |
//! | `args` | the arguments of a message |
//! | `language` | a language tag, and a language that a game offers |
//! | `system` | the languages of the system or the browser |
//! | `fonts` | which fonts a language uses |
//! | `fluent` | translations in Fluent files |

mod args;
#[cfg(feature = "fluent")]
mod fluent;
mod fonts;
mod language;
mod system;
mod translator;

pub use args::{ArgValue, Args};
#[cfg(feature = "fluent")]
pub use fluent::*;
pub use fonts::LanguageFonts;
pub use language::{Language, LanguageError, LanguageSpec};
pub use system::{linux_languages, os_languages};
pub(crate) use translator::is_same;
pub use translator::{TranslateError, Translator};
#[cfg(feature = "plugin")]
pub use translator::{TranslationSystems, UiTranslator};
