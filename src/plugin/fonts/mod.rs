//! The fonts that text is set in.
//!
//! | File | What it holds |
//! | --- | --- |
//! | this one | [`Fonts`]: loading, families, languages |
//! | `registration` | adding and removing the faces of a font file, also for font assets |

mod registration;
#[cfg(test)]
mod tests;

pub(super) use registration::ActiveFont;
pub(crate) use registration::{FontFile, RegisteredFont};

use crate::{revision::next_revision, translation::LanguageFonts};
use bevy_ecs::prelude::*;
use parley::{
    FontContext,
    fontique::{Collection, CollectionOptions},
};
use registration::Registration;
use smol_str::SmolStr;
use std::collections::HashMap;

/// The fonts that text is set in. Only fonts loaded here are used, never those
/// of the system, and the crate carries none of its own.
///
/// The first family loaded is the default family. A character that none of a
/// text's families has comes from the default family, then from the families
/// for the language of the text, then from the other loaded families in load
/// order.
#[derive(Resource)]
pub struct Fonts {
    context: FontContext,
    /// The loaded families in load order, each once.
    families: Vec<SmolStr>,
    /// Empty while no font is loaded.
    default_family: SmolStr,
    languages: LanguageFonts,
    /// A new number after every change that can change how text is shaped. No
    /// two `Fonts` share one.
    generation: u64,
    /// The faces of each font asset.
    registrations: HashMap<FontFile, Registration>,
    /// The font assets that are registered here.
    pub(super) active_assets: HashMap<FontFile, ActiveFont>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            context: FontContext {
                collection: Collection::new(CollectionOptions {
                    shared: false,
                    system_fonts: false,
                }),
                source_cache: Default::default(),
            },
            families: Vec::new(),
            default_family: SmolStr::default(),
            languages: LanguageFonts::default(),
            generation: next_revision(),
            registrations: HashMap::new(),
            active_assets: HashMap::new(),
        }
    }
}

impl Fonts {
    /// Loads every face in `data`, a font file or collection, and returns the
    /// name of its first family.
    ///
    /// The data is kept without a copy: a `&'static [u8]` from
    /// `include_bytes!`, a `Vec<u8>` or an `Arc<[u8]>`.
    pub fn load(&mut self, data: impl AsRef<[u8]> + Send + Sync + 'static) -> Result<SmolStr> {
        self.load_named(data, None, "the data")
    }

    /// Like [`load`](Self::load), but under the family name `family`.
    pub fn load_as(
        &mut self,
        family: &str,
        data: impl AsRef<[u8]> + Send + Sync + 'static,
    ) -> Result<SmolStr> {
        self.load_named(data, Some(family), "the data")
    }

    /// Reads the file into memory and loads it like [`load`](Self::load).
    ///
    /// Browsers have no file system, so this method is missing there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_path(&mut self, path: impl AsRef<std::path::Path>) -> Result<SmolStr> {
        let path = path.as_ref();
        let data = std::fs::read(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        self.load_named(data, None, &path.display().to_string())
    }

    /// Makes `family` the default family. It is used for text without a family
    /// of its own, and it is the first fallback for all other text.
    pub fn set_default_family(&mut self, family: &str) {
        if self.default_family != family {
            self.default_family = family.into();
            self.generation = next_revision();
        }
    }

    /// The default family; empty until a font is loaded.
    pub fn default_family(&self) -> &str {
        &self.default_family
    }

    /// Sets the default language for shaping, and the fallback families of each
    /// language. Settings of the same generation change nothing.
    pub fn set_languages(&mut self, languages: LanguageFonts) {
        if self.languages.generation() != languages.generation() {
            self.languages = languages;
            self.generation = next_revision();
        }
    }

    /// The language for shaping, and the fallback families.
    pub fn languages(&self) -> &LanguageFonts {
        &self.languages
    }

    /// Whether a font of `family` is loaded. ASCII case is ignored.
    pub fn contains(&self, family: &str) -> bool {
        self.families
            .iter()
            .any(|loaded| loaded.eq_ignore_ascii_case(family))
    }

    /// The loaded families in load order.
    pub fn families(&self) -> impl Iterator<Item = &str> {
        self.families.iter().map(SmolStr::as_str)
    }

    /// Whether no font is loaded.
    pub(crate) fn is_empty(&self) -> bool {
        self.families.is_empty()
    }

    /// A number for these fonts as they are.
    ///
    /// Loading or removing a font, another default family and other language
    /// settings each give a new number. No other `Fonts` has the same.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// The parley font context, the loaded families in load order, the default
    /// family and the language settings.
    pub(crate) fn parts(&mut self) -> (&mut FontContext, &[SmolStr], &str, &LanguageFonts) {
        (
            &mut self.context,
            &self.families,
            &self.default_family,
            &self.languages,
        )
    }
}
