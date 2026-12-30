//! Loading of the Fluent files that a language needs.

use std::path::Path;

use bevy::asset::{
    Asset, AssetLoader, AssetServer, Assets, Handle, LoadContext, LoadState, io::Reader,
};
use tracing::{error, warn};

use crate::{
    plugin::assets::read_text,
    revision::next_revision,
    translation::{Catalog, Language, ParseError},
};

/// The text of a Fluent file.
#[derive(Asset, bevy_reflect::TypePath)]
pub(super) struct FtlText {
    text: String,
    /// Differs after each load, so that a reload is noticed.
    version: u64,
}

#[derive(bevy_reflect::TypePath)]
pub(super) struct FtlLoader;

impl AssetLoader for FtlLoader {
    type Asset = FtlText;
    type Settings = ();
    type Error = String;

    fn extensions(&self) -> &[&str] {
        &["ftl"]
    }

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        context: &mut LoadContext<'_>,
    ) -> Result<FtlText, String> {
        Ok(FtlText {
            text: read_text(reader, context.path().path()).await?,
            version: next_revision(),
        })
    }
}

/// A catalog and the files of its active language's chain.
pub(super) struct Chain {
    pub(super) catalog: Catalog,
    /// Empty until [`Chain::start`].
    files: Vec<ChainFile>,
}

/// The version of a file that failed to load. No text has it, as revisions
/// start at 1.
const FAILED: u64 = 0;

/// One Fluent file of a chain, and the asset version its catalog holds.
#[derive(Clone)]
struct ChainFile {
    language: Language,
    name: String,
    handle: Handle<FtlText>,
    /// `None` before the file has loaded, and [`FAILED`] after an error.
    version: Option<u64>,
}

impl Chain {
    pub(super) fn new(catalog: Catalog) -> Self {
        Self {
            catalog,
            files: Vec::new(),
        }
    }

    pub(super) fn is_started(&self) -> bool {
        !self.files.is_empty()
    }

    /// Starts to load the files of the chain. Files that `previous` has too
    /// are taken from it, and the catalog forgets its other files.
    pub(super) fn start(&mut self, assets: &AssetServer, root: &Path, previous: &Chain) {
        let chain = self.catalog.languages().chain(self.catalog.active());
        // The catalog keeps the messages of shared files, with the entries
        // that a broken reload would have lost.
        for file in &previous.files {
            if chain.contains(&file.language) {
                self.files.push(file.clone());
            } else {
                self.catalog.remove_file(&file.language, &file.name);
            }
        }
        let languages = self.catalog.languages();
        for language in chain {
            let is_shared = previous.files.iter().any(|file| file.language == language);
            if is_shared || languages.is_pseudo(&language) {
                continue;
            }
            for name in languages.files() {
                let path = root.join(language.as_str()).join(name);
                self.files.push(ChainFile {
                    language: language.clone(),
                    name: name.clone(),
                    handle: assets.load(path),
                    version: None,
                });
            }
        }
    }

    /// Puts every file that has loaded since the last call into the catalog.
    /// Returns whether all files have loaded or failed.
    pub(super) fn sync(
        &mut self,
        texts: &Assets<FtlText>,
        assets: &AssetServer,
        root: &Path,
    ) -> bool {
        let mut is_settled = true;
        for file in &mut self.files {
            if let Some(FtlText { text, version }) = texts.get(&file.handle) {
                if file.version.replace(*version) != Some(*version) {
                    let errors = self.catalog.insert_file(&file.language, &file.name, text);
                    log_parse_errors(root, errors);
                }
            } else if let LoadState::Failed(error) = assets.load_state(file.handle.id()) {
                if file.version.replace(FAILED) == Some(FAILED) {
                    continue;
                }
                if file.language == self.catalog.languages().source().id {
                    error!("failed to load source translation: {error}");
                } else {
                    warn!("failed to load translation: {error}");
                }
            } else {
                is_settled = false;
            }
        }
        is_settled
    }
}

fn log_parse_errors(root: &Path, errors: Vec<ParseError>) {
    for error in errors {
        let path = root.join(error.language.as_str()).join(error.file);
        error!(
            "{}:{}:{}: {}",
            path.display(),
            error.line,
            error.column,
            error.message
        );
    }
}
