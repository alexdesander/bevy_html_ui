//! HTML files as assets.

use super::{
    Sheets,
    css::{imported_sheets, load_sheet},
    font::{Faces, load_font_faces},
    paths::{located, resolve_logged},
    read::read_text,
};
use crate::{
    Dom, Location, NodeId,
    css::Stylesheet,
    html::{self, StyleSource},
    revision::next_revision,
};
use bevy::asset::{Asset, AssetLoader, LoadContext, io::Reader};
use bevy_reflect::TypePath;
use smol_str::SmolStr;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use tracing::warn;

/// A parsed HTML file.
///
/// Every [`UiDocument`](crate::UiDocument) that names the file shares it. It
/// holds the tree that each of them starts from, and the stylesheets and fonts
/// that the file needs.
#[derive(Asset, TypePath)]
pub struct DocumentSource {
    /// The HTML file.
    pub(crate) path: PathBuf,
    pub(crate) dom: Dom,
    /// Its `<link>`s and `<style>`s, in the order of the document.
    pub(crate) styles: Vec<StyleSource>,
    pub(crate) style_attributes: Vec<(NodeId, Location)>,
    pub(crate) image_sources: Vec<(NodeId, Location)>,
    /// Where its bindings are, as the parser found them.
    pub(crate) binding_locations: Vec<(NodeId, Option<SmolStr>, Vec<Location>)>,
    /// The parsed `<style>` elements, by where their text starts.
    pub(crate) inline: Vec<(Location, Arc<Stylesheet>)>,
    /// The stylesheet files of the `<link>`s, and those that the `<style>`s
    /// import.
    pub(crate) sheets: Sheets,
    /// The fonts of the `@font-face` rules in `<style>`s. The handles keep them
    /// loaded.
    pub(super) fonts: Faces,
    /// Another number for each time the file was loaded.
    pub(in crate::plugin) version: u64,
}

impl DocumentSource {
    /// Parses `text`, the content of the file at `path`, and logs its warnings.
    ///
    /// The files that it names are not loaded yet: `sheets` and `fonts` are
    /// empty.
    pub(in crate::plugin) fn parse(path: &Path, text: &str) -> Result<Self, String> {
        let parsed = html::parse(text).map_err(|error| located(path, &error))?;
        for warning in &parsed.warnings {
            warn!("{}", located(path, warning));
        }
        let mut inline = Vec::new();
        for source in &parsed.styles {
            if let StyleSource::Inline { css, location, .. } = source {
                let (sheet, diagnostics) = Stylesheet::parse(css, *location);
                for diagnostic in &diagnostics {
                    warn!("{}", located(path, diagnostic));
                }
                inline.push((*location, Arc::new(sheet)));
            }
        }
        Ok(DocumentSource {
            path: path.to_owned(),
            dom: parsed.dom,
            styles: parsed.styles,
            style_attributes: parsed.style_attributes,
            image_sources: parsed.image_sources,
            binding_locations: parsed.binding_locations,
            inline,
            sheets: Vec::new(),
            fonts: Vec::new(),
            version: next_revision(),
        })
    }
}

#[derive(TypePath)]
pub(super) struct HtmlLoader;

impl AssetLoader for HtmlLoader {
    type Asset = DocumentSource;
    type Settings = ();
    type Error = String;

    fn extensions(&self) -> &[&str] {
        &["html"]
    }

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        ctx: &mut LoadContext<'_>,
    ) -> Result<DocumentSource, String> {
        let path = ctx.path().path().to_owned();
        let text = read_text(reader, &path).await?;
        let mut document = DocumentSource::parse(&path, &text)?;
        for source in &document.styles {
            if let StyleSource::Link { href, location, .. } = source
                && let Some(path) = resolve_logged(&path, href, *location)
            {
                document.sheets.push(load_sheet(ctx, path));
            }
        }
        for (_, sheet) in &document.inline {
            // No stylesheet imports a document, so these imports cannot be
            // circular.
            let imports = imported_sheets(&path, sheet);
            document
                .sheets
                .extend(imports.into_iter().map(|(path, _)| load_sheet(ctx, path)));
            document.fonts.extend(load_font_faces(ctx, &path, sheet));
        }
        Ok(document)
    }
}
