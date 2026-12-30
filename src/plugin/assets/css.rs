//! Stylesheet files as assets.

use super::{
    Sheets,
    font::{Faces, load_font_faces},
    paths::{located, resolve_logged},
    read::read_text,
};
use crate::{
    Diagnostic, Location,
    css::{Rule, Stylesheet},
    revision::next_revision,
};
use bevy::asset::{Asset, AssetLoader, Handle, LoadContext, io::Reader};
use bevy_reflect::TypePath;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tracing::warn;

/// A parsed stylesheet file, shared by every document that uses it.
#[derive(Asset, TypePath)]
pub struct SheetSource {
    pub(crate) sheet: Arc<Stylesheet>,
    /// The files that its `@import`s name.
    pub(crate) imports: Sheets,
    /// Its own file.
    file: PathBuf,
    /// Where the loader recorded its imports, under its version.
    recorded: Arc<Mutex<Imports>>,
    /// The fonts of its `@font-face` rules. The handles keep them loaded.
    pub(super) fonts: Faces,
    /// Another number for each time the file was loaded. It is never 0.
    pub(in crate::plugin) version: u64,
}

impl Drop for SheetSource {
    fn drop(&mut self) {
        let mut imports = self.recorded.lock().unwrap();
        // After a reload the record belongs to the newer sheet.
        if imports
            .held
            .get(&self.file)
            .is_some_and(|held| held.version == self.version)
        {
            imports.held.remove(&self.file);
        }
    }
}

/// Which stylesheet files hold handles to which others.
///
/// Assets that hold each other are never freed. So the loader leaves out every
/// import that would close a circle.
#[derive(Default)]
struct Imports {
    /// By the importing file.
    held: HashMap<PathBuf, HeldImports>,
}

struct HeldImports {
    /// The version of the sheet that recorded them.
    version: u64,
    files: Vec<PathBuf>,
}

/// What [`Imports::record`] did with the imports of a sheet.
struct Recorded {
    /// The version for the sheet.
    version: u64,
    /// The files that the sheet may hold.
    held: Vec<PathBuf>,
    /// The imports that would close a circle.
    circular: Vec<(PathBuf, Location)>,
}

impl Imports {
    /// Records that the sheet in `file` holds `imports`, except for those that
    /// already hold it.
    fn record(&mut self, file: &Path, imports: Vec<(PathBuf, Location)>) -> Recorded {
        let (circular, held): (Vec<_>, Vec<_>) = imports
            .into_iter()
            .partition(|(path, _)| self.holds(path, file));
        let held: Vec<PathBuf> = held.into_iter().map(|(path, _)| path).collect();
        let version = next_revision();
        self.held.insert(
            file.to_owned(),
            HeldImports {
                version,
                files: held.clone(),
            },
        );
        Recorded {
            version,
            held,
            circular,
        }
    }

    /// Whether `from` is `to`, or holds it directly or through other files.
    fn holds(&self, from: &Path, to: &Path) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![from];
        while let Some(file) = stack.pop() {
            if file == to {
                return true;
            }
            if seen.insert(file)
                && let Some(held) = self.held.get(file)
            {
                stack.extend(held.files.iter().map(PathBuf::as_path));
            }
        }
        false
    }
}

#[derive(TypePath, Default)]
pub(super) struct CssLoader(Arc<Mutex<Imports>>);

impl AssetLoader for CssLoader {
    type Asset = SheetSource;
    type Settings = ();
    type Error = String;

    fn extensions(&self) -> &[&str] {
        &["css"]
    }

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        ctx: &mut LoadContext<'_>,
    ) -> Result<SheetSource, String> {
        let file = ctx.path().path().to_owned();
        let text = read_text(reader, &file).await?;
        let (sheet, diagnostics) = Stylesheet::parse(&text, Location::START);
        for diagnostic in diagnostics {
            warn!("{}", located(&file, &diagnostic));
        }
        let imports = imported_sheets(&file, &sheet);
        let recorded = self.0.lock().unwrap().record(&file, imports);
        for (path, location) in recorded.circular {
            let message = format!(
                "\"{}\" is not imported: its imports come back to this sheet",
                path.display()
            );
            warn!("{}", located(&file, &Diagnostic { location, message }));
        }
        let imports = recorded
            .held
            .into_iter()
            .map(|path| load_sheet(ctx, path))
            .collect();
        Ok(SheetSource {
            fonts: load_font_faces(ctx, &file, &sheet),
            sheet: Arc::new(sheet),
            imports,
            file,
            recorded: self.0.clone(),
            version: recorded.version,
        })
    }
}

/// Starts to load the stylesheet at `path`, unless it is loaded.
pub(super) fn load_sheet(
    ctx: &mut LoadContext<'_>,
    path: PathBuf,
) -> (PathBuf, Handle<SheetSource>) {
    let sheet = ctx.load(path.clone());
    (path, sheet)
}

/// The files that the `@import`s of `sheet` name, and where each rule is.
///
/// `file` is the file of the sheet. URLs that load nothing are logged.
pub(super) fn imported_sheets(file: &Path, sheet: &Stylesheet) -> Vec<(PathBuf, Location)> {
    // An `@import` inside of another rule has no effect.
    sheet
        .rules
        .iter()
        .filter_map(|rule| match rule {
            Rule::Import(import) => {
                let path = resolve_logged(file, &import.url, import.location)?;
                Some((path, import.location))
            }
            _ => None,
        })
        .collect()
}
