//! The stylesheets of a document, and those that they import.

use super::UiInstance;
use crate::{
    Location,
    css::{LoadedSheet, Stylesheet, expand_sheets},
    plugin::assets::{DocumentSource, SheetSource, located, resolve_url},
};
use bevy::asset::{AssetServer, Assets, Handle};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};
use tracing::warn;

/// A stylesheet file that a document uses.
pub(super) struct SheetFile {
    path: PathBuf,
    handle: Handle<SheetSource>,
    /// The version of the asset. 0 if it failed to load.
    version: u64,
}

impl SheetFile {
    /// Whether the asset was loaded again, or went away, since it was listed.
    pub(super) fn changed(&self, assets: &Assets<SheetSource>) -> bool {
        version_of(assets.get(&self.handle)) != self.version
    }
}

/// The version of a loaded sheet, or 0.
fn version_of(sheet: Option<&SheetSource>) -> u64 {
    sheet.map_or(0, |sheet| sheet.version)
}

/// The stylesheets that `source` uses and those that they import, depth first,
/// each once.
///
/// `None` while one of them loads. One that failed is in the list.
pub(super) fn sheet_files(
    server: &AssetServer,
    assets: &Assets<SheetSource>,
    source: &DocumentSource,
) -> Option<Vec<SheetFile>> {
    let mut files = Vec::new();
    let mut seen: HashSet<&Path> = HashSet::new();
    let mut stack: Vec<&(PathBuf, Handle<SheetSource>)> = source.sheets.iter().rev().collect();
    while let Some((path, handle)) = stack.pop() {
        if !seen.insert(path) {
            continue;
        }
        let sheet = assets.get(handle);
        if let Some(sheet) = sheet {
            stack.extend(sheet.imports.iter().rev());
        } else if !server.load_state(handle.id()).is_failed() {
            return None;
        }
        files.push(SheetFile {
            path: path.clone(),
            handle: handle.clone(),
            version: version_of(sheet),
        });
    }
    Some(files)
}

impl UiInstance {
    /// Sets the stylesheets of `source` on the document: its `<style>`s and
    /// `files`, in the order of the cascade. Logs what is wrong with the imports.
    pub(super) fn use_sheets(
        &mut self,
        source: &DocumentSource,
        files: Vec<SheetFile>,
        assets: &Assets<SheetSource>,
    ) {
        // A sheet that failed to load gives no rules.
        let loaded: HashMap<&Path, &Arc<Stylesheet>> = files
            .iter()
            .filter(|file| file.version > 0)
            .map(|file| (&*file.path, &assets.get(&file.handle).unwrap().sheet))
            .collect();
        let mut load = |url: &str, importer: Option<&str>| {
            let base = importer.map_or(source.path.as_path(), Path::new);
            let path = resolve_url(base, url).ok()?;
            let sheet = loaded.get(path.as_path())?;
            Some(LoadedSheet {
                sheet: Arc::clone(sheet),
                url: path.to_string_lossy().into_owned(),
            })
        };
        let mut inline = |_: &str, location: Location| {
            let parsed = source.inline.iter().find(|(start, _)| *start == location);
            let (_, sheet) = parsed.expect("the source holds each of its `<style>`s parsed");
            sheet.clone()
        };
        let (entries, diagnostics) = expand_sheets(&source.styles, &mut load, &mut inline);
        for diagnostic in &diagnostics {
            warn!("{}", located(&source.path, diagnostic));
        }
        self.sheet_paths = entries
            .iter()
            .map(|entry| {
                loaded
                    .iter()
                    .find(|(_, sheet)| Arc::ptr_eq(sheet, &entry.sheet))
                    .map_or_else(|| source.path.clone(), |(path, _)| path.to_path_buf())
            })
            .collect();
        self.document.set_sheets(entries);
        self.sheets = files;
        self.sheets_set = true;
    }
}
