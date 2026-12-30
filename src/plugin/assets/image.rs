//! The loader of the images that documents use.

use super::read::read_bytes;
use crate::render::image::UiImage;
use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use bevy_reflect::TypePath;

/// Decodes images whose sides are at most as long as this limit, in pixels.
///
/// It takes no file extensions from Bevy's own image loader: the type of the
/// handle selects it.
#[derive(TypePath)]
pub(in crate::plugin) struct ImageLoader(pub u32);

impl AssetLoader for ImageLoader {
    type Asset = UiImage;
    type Settings = ();
    type Error = String;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        ctx: &mut LoadContext<'_>,
    ) -> Result<UiImage, String> {
        UiImage::decode(&read_bytes(reader).await?, self.0)
            .map_err(|error| format!("{}:1:1: {error}", ctx.path().path().display()))
    }
}
