//! The plugin that loads translations and switches between languages.
//!
//! [`Translations`] holds the catalog on screen. A switch builds a second one
//! next to it, which takes its place when all files have loaded or failed.

mod chain;

use std::{fmt, path::PathBuf, sync::Arc};

use bevy::{
    app::{App, Plugin, PreUpdate},
    asset::{AssetApp, AssetServer, AssetTrackingSystems, Assets},
    window::RequestRedraw,
};
use bevy_ecs::prelude::*;
use tracing::warn;

use super::{Args, Catalog, Language, Languages, negotiate};
use crate::{
    Fonts,
    translation::{LanguageError, LanguageFonts, TranslationSystems, UiTranslator, os_languages},
};
use chain::{Chain, FtlLoader, FtlText};

/// Loads Fluent messages and applies the active language to the UI.
#[derive(Clone, Debug)]
pub struct TranslationPlugin {
    /// The game's declarations. Without them the plugin does nothing.
    pub languages: Option<Languages>,
    /// Directory under the asset root containing one folder per language.
    pub root: PathBuf,
    /// The player's saved language tag. Without a valid one, the plugin
    /// negotiates with the languages of the system or the browser.
    pub language: Option<String>,
}

impl Default for TranslationPlugin {
    fn default() -> Self {
        Self {
            languages: None,
            root: "locales".into(),
            language: None,
        }
    }
}

impl Plugin for TranslationPlugin {
    fn build(&self, app: &mut App) {
        let Some(languages) = &self.languages else {
            return;
        };
        if !app.world().contains_resource::<AssetServer>() {
            warn!("TranslationPlugin needs AssetPlugin added before it");
            return;
        }
        let mut catalog =
            Catalog::new(languages.clone()).expect("invalid translation declarations");
        let saved = self.language.as_deref().and_then(|id| {
            parse_language(id, languages)
                .inspect_err(|error| warn!("ignoring saved language {id:?}: {error}"))
                .ok()
        });
        let active = saved.unwrap_or_else(|| negotiate(&os_languages(), languages));
        catalog.set_active(&active).unwrap();
        app.init_asset::<FtlText>()
            .register_asset_loader(FtlLoader)
            .add_message::<RequestRedraw>()
            .insert_resource(UiTranslator(Arc::new(catalog.clone())))
            .insert_resource(Translations {
                root: self.root.clone(),
                shown: Chain::new(catalog.clone()),
                pending: Some(Chain::new(catalog)),
            })
            .configure_sets(
                PreUpdate,
                TranslationSystems::Load.after(AssetTrackingSystems),
            )
            .configure_sets(
                PreUpdate,
                TranslationSystems::Apply.after(TranslationSystems::Load),
            )
            .add_systems(PreUpdate, load.in_set(TranslationSystems::Load))
            .add_systems(
                PreUpdate,
                (set_translator, set_fonts).in_set(TranslationSystems::Apply),
            );
    }
}

/// Why a language request was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetLanguageError {
    /// An invalid language tag.
    Invalid(LanguageError),
    /// A valid tag the game does not offer.
    Unknown(Language),
}

impl fmt::Display for SetLanguageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(error) => error.fmt(f),
            Self::Unknown(language) => write!(f, "unknown language {language}"),
        }
    }
}

impl std::error::Error for SetLanguageError {}

/// The declared language that `id` names.
fn parse_language(id: &str, languages: &Languages) -> Result<Language, SetLanguageError> {
    let language = Language::parse(id).map_err(SetLanguageError::Invalid)?;
    if languages.get(&language).is_none() {
        return Err(SetLanguageError::Unknown(language));
    }
    Ok(language)
}

/// The messages on screen and the language the game has requested.
#[derive(Resource)]
pub struct Translations {
    root: PathBuf,
    shown: Chain,
    /// The requested language, until its files have loaded.
    pending: Option<Chain>,
}

impl Translations {
    /// The currently shown catalog.
    pub fn catalog(&self) -> &Catalog {
        &self.shown.catalog
    }

    /// Whether the initial language and its fallbacks have finished loading.
    pub fn ready(&self) -> bool {
        self.catalog().ready()
    }

    /// The language on screen.
    pub fn language(&self) -> &Language {
        self.catalog().active()
    }

    /// The latest choice, even while its files load.
    pub fn requested(&self) -> &Language {
        self.pending
            .as_ref()
            .unwrap_or(&self.shown)
            .catalog
            .active()
    }

    /// The game's declarations.
    pub fn languages(&self) -> &Languages {
        self.catalog().languages()
    }

    /// Requests a switch, canceling any earlier request. The current messages
    /// stay visible until every file in the new chain has loaded or failed.
    pub fn set_language(&mut self, id: &str) -> Result<(), SetLanguageError> {
        let language = parse_language(id, self.languages())?;
        if &language != self.requested() {
            self.pending = (!self.ready() || &language != self.language()).then(|| {
                let mut catalog = self.catalog().clone();
                catalog.set_active(&language).unwrap();
                Chain::new(catalog)
            });
        }
        Ok(())
    }

    /// Formats a message, or returns an empty string until [`Self::ready`].
    pub fn format(&self, id: &str, args: &Args) -> String {
        self.catalog().format(id, args)
    }

    /// Changes when a new catalog or a reload becomes visible.
    pub fn revision(&self) -> u64 {
        self.catalog().revision()
    }
}

/// Completes a pending switch once all its files have settled, otherwise
/// applies reloads to the shown chain.
fn load(
    texts: Res<Assets<FtlText>>,
    assets: Res<AssetServer>,
    mut translations: ResMut<Translations>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let Translations {
        root,
        shown,
        pending,
    } = &mut *translations;
    if let Some(next) = pending {
        if !next.is_started() {
            next.start(&assets, root, shown);
        }
        if next.sync(&texts, &assets, root) {
            *shown = pending.take().unwrap();
            shown.catalog.mark_ready();
            return;
        }
        // Bevy does not wake a sleeping app when a file arrives.
        redraw.write(RequestRedraw);
    }
    shown.sync(&texts, &assets, root);
}

/// Gives the documents the catalog on screen, if it changed.
fn set_translator(
    translations: Res<Translations>,
    mut translator: ResMut<UiTranslator>,
    mut revision: Local<u64>,
) {
    if *revision != translations.revision() {
        *revision = translations.revision();
        translator.0 = Arc::new(translations.catalog().clone());
    }
}

/// Tells [`Fonts`] the language on screen. It does so again when `Fonts` was
/// replaced or got other language settings.
fn set_fonts(
    translations: Res<Translations>,
    fonts: Option<ResMut<Fonts>>,
    mut shown: Local<Option<Language>>,
    mut generation: Local<u64>,
) {
    let Some(mut fonts) = fonts else { return };
    let language = translations.language();
    if fonts.languages().generation() != *generation || shown.as_ref() != Some(language) {
        *shown = Some(language.clone());
        let mut languages = LanguageFonts::from_languages(translations.languages());
        languages.set_active(Some(language.clone()));
        *generation = languages.generation();
        fonts.set_languages(languages);
    }
}
