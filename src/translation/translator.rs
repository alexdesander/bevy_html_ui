//! Where the texts of `t()` come from.

use std::{fmt, sync::Arc};

use super::Args;

/// Gives the texts for `t()`. Implement it to use a translation library of
/// your choice.
///
/// ```
/// use bevy_html_ui::translation::{Args, TranslateError, Translator};
///
/// struct German;
///
/// impl Translator for German {
///     fn revision(&self) -> u64 {
///         0
///     }
///
///     fn translate(&self, id: &str, _: &Args) -> Result<String, TranslateError> {
///         match id {
///             "inventory" => Ok("Inventar".into()),
///             _ => Err(TranslateError::new(format!("there is no message `{id}`"))),
///         }
///     }
/// }
/// ```
pub trait Translator: Send + Sync + 'static {
    /// A number that changes whenever any text does. The bindings that call
    /// `t()` are then evaluated again. It is asked for at every update.
    fn revision(&self) -> u64;

    /// The text of the message `id`. An error is reported at the binding,
    /// which then shows nothing. For a fallback, return its text instead.
    fn translate(&self, id: &str, args: &Args) -> Result<String, TranslateError>;
}

/// Why a [`Translator`] has no text for a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranslateError(String);

impl TranslateError {
    /// An error with this message.
    pub fn new(message: impl Into<String>) -> TranslateError {
        TranslateError(message.into())
    }
}

impl fmt::Display for TranslateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TranslateError {}

/// Whether both are the same translator, not only equal ones.
pub(crate) fn is_same(a: Option<&Arc<dyn Translator>>, b: Option<&Arc<dyn Translator>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)),
        (None, None) => true,
        _ => false,
    }
}

/// The translator of all documents. Without this resource, `t()` is an error.
///
/// Insert it or replace what is in it at any time. The `TranslationPlugin` of
/// the feature `fluent` does so itself.
#[cfg(feature = "plugin")]
#[derive(bevy_ecs::resource::Resource, Clone)]
pub struct UiTranslator(pub Arc<dyn Translator>);

/// Where translations change during a frame, in `PreUpdate`.
#[cfg(feature = "plugin")]
#[derive(bevy_ecs::schedule::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TranslationSystems {
    /// The `TranslationPlugin` applies reloads and completes switches, after
    /// Bevy's `AssetTrackingSystems`.
    Load,
    /// The active language is applied to the texts and the fonts. Documents
    /// take their [`UiTranslator`] afterwards.
    Apply,
}
