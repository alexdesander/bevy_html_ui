//! Font files as assets, and their registration in [`Fonts`].

use super::{DocumentSource, SheetSource, paths::resolve_logged, read::read_bytes};
use crate::{
    css::{Rule, Stylesheet},
    plugin::fonts::{ActiveFont, FontFile, Fonts, RegisteredFont},
    revision::next_revision,
};
use bevy::asset::{Asset, AssetEvent, AssetLoader, Assets, Handle, LoadContext, io::Reader};
use bevy_ecs::prelude::*;
use bevy_reflect::TypePath;
use smol_str::SmolStr;
use std::{collections::HashMap, path::Path, sync::Arc};
use tracing::warn;

/// A font file.
///
/// While a handle keeps it loaded, [`Fonts`] offers it under the families that
/// the file names, and under the names that `@font-face` rules give it.
///
/// Do not also give the same font to [`Fonts::load`]: unloading this asset
/// removes its faces for both.
#[derive(Asset, TypePath)]
pub struct Font {
    file: FontFile,
    data: Arc<[u8]>,
    family: SmolStr,
    /// Another number for each time the file was loaded.
    version: u64,
}

impl Font {
    /// The first family in the file.
    pub fn family(&self) -> &str {
        &self.family
    }
}

#[derive(TypePath)]
pub(super) struct FontLoader;

impl AssetLoader for FontLoader {
    type Asset = Font;
    type Settings = ();
    type Error = String;

    fn extensions(&self) -> &[&str] {
        &["ttf", "otf", "ttc"]
    }

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        ctx: &mut LoadContext<'_>,
    ) -> Result<Font, String> {
        let data: Arc<[u8]> = read_bytes(reader).await?.into();
        let file = FontFile::new(ctx.path().path());
        // A registration in fonts of its own checks the file and finds its
        // family.
        let font = RegisteredFont::register(&mut Fonts::default(), file.clone(), data.clone())
            .map_err(|error| format!("{}:1:1: {error}", file.path.display()))?;
        Ok(Font {
            file,
            data,
            family: font.family().into(),
            version: next_revision(),
        })
    }
}

/// The fonts that the `@font-face` rules of a file name, each under the family
/// of its rule.
pub(super) type Faces = Vec<(FontFile, Handle<Font>)>;

/// Starts to load the fonts that the `@font-face` rules of `sheet` name.
///
/// `file` is the file of the sheet. URLs that load nothing are logged.
pub(super) fn load_font_faces(ctx: &mut LoadContext<'_>, file: &Path, sheet: &Stylesheet) -> Faces {
    let mut fonts = Vec::new();
    // `@media` and `@starting-style` rules can contain font faces.
    let mut rules: Vec<&Rule> = sheet.rules.iter().collect();
    while let Some(rule) = rules.pop() {
        match rule {
            Rule::Media(media) => rules.extend(&media.rules),
            Rule::StartingStyle(inner) => rules.extend(inner),
            Rule::FontFace(face) => {
                if let Some(url) = face.sources.first()
                    && let Some(path) = resolve_logged(file, url, face.location)
                {
                    fonts.push((FontFile::named(&path, &face.family), ctx.load(path)));
                }
            }
            _ => {}
        }
    }
    fonts
}

/// The [`Fonts`] generation after the last registration.
///
/// If the game removes the resource and inserts it again, it may have missed
/// assets in between. The number then differs, and the fonts are registered
/// again.
#[derive(Resource, Default)]
pub(in crate::plugin) struct RegisteredFontGeneration(Option<u64>);

/// Whether [`register_fonts`] has something to do.
///
/// Bevy marks every `Assets` as changed in each frame, so this looks at the
/// asset events.
pub(in crate::plugin) fn fonts_pending(
    mut documents: MessageReader<AssetEvent<DocumentSource>>,
    mut sheets: MessageReader<AssetEvent<SheetSource>>,
    mut assets: MessageReader<AssetEvent<Font>>,
    fonts: Res<Fonts>,
    registered: Res<RegisteredFontGeneration>,
) -> bool {
    documents.read().count() + sheets.read().count() + assets.read().count() > 0
        || registered.0 != Some(fonts.generation())
}

/// Registers the loaded fonts in [`Fonts`], and removes those that are gone.
pub(in crate::plugin) fn register_fonts(
    documents: Res<Assets<DocumentSource>>,
    sheets: Res<Assets<SheetSource>>,
    assets: Res<Assets<Font>>,
    mut fonts: ResMut<Fonts>,
    mut registered: ResMut<RegisteredFontGeneration>,
) {
    let named = documents
        .iter()
        .map(|(_, doc)| &doc.fonts)
        .chain(sheets.iter().map(|(_, sheet)| &sheet.fonts))
        .flatten()
        .filter_map(|(id, handle)| {
            let font = assets.get(handle)?;
            // A name that the file has itself needs no second registration.
            (id.family.as_deref() != Some(font.family())).then_some((id, font))
        });
    let mut previous = std::mem::take(&mut fonts.active_assets);
    let mut active = HashMap::new();
    for (id, font) in named.chain(assets.iter().map(|(_, font)| (&font.file, font))) {
        if active.contains_key(id) {
            continue;
        }
        if previous
            .get(id)
            .is_some_and(|known| known.version == font.version)
        {
            active.insert(id.clone(), previous.remove(id).unwrap());
            continue;
        }
        match RegisteredFont::register(&mut fonts, id.clone(), font.data.clone()) {
            Ok(registration) => {
                let known = ActiveFont {
                    version: font.version,
                    font: registration,
                };
                active.insert(id.clone(), known);
            }
            Err(error) => warn!("{error}"),
        }
    }
    for old in previous.into_values() {
        old.font.unregister(&mut fonts);
    }
    fonts.active_assets = active;
    registered.0 = Some(fonts.generation());
}
