//! The images of a document: files, and textures of the game.
//!
//! The document says which images it uses, and gets the size and the state of
//! each. The renderer reads from the instance where the pixels are.

use super::UiInstance;
use crate::{
    Diagnostic, Document, ImageBase, ImageId, ImageState, UsedImage,
    limits::MAX_IMAGES,
    paint::{Item, Paint},
    plugin::{
        UiTextures,
        assets::{located, resolve_url},
        textures::{TextureRef, texture_name},
    },
    render::image::UiImage,
    revision::next_revision,
};
use bevy::asset::{AssetId, AssetServer, Assets, Handle, LoadState};
use bevy_ecs::{prelude::*, system::SystemParam};
use std::{collections::HashSet, mem, path::Path, sync::Arc};
use tracing::warn;

/// Where the images of documents come from.
#[derive(SystemParam)]
pub(in crate::plugin) struct ImageStores<'w> {
    server: Res<'w, AssetServer>,
    files: Res<'w, Assets<UiImage>>,
    textures: Res<'w, UiTextures>,
}

/// An image that a document uses.
#[derive(Clone)]
pub(super) struct InstanceImage {
    id: ImageId,
    origin: Origin,
    /// The version of the file or texture that the document knows. `None` while
    /// it knows none.
    version: Option<u64>,
    pub(super) loading: bool,
}

#[derive(Clone)]
enum Origin {
    File(Handle<UiImage>),
    Texture(GameTexture),
    /// The URL names nothing that can be loaded.
    Nowhere,
}

/// A texture that the game registered in [`UiTextures`].
#[derive(Clone)]
struct GameTexture {
    name: Arc<str>,
    /// `None` while it cannot be shown.
    texture: Option<TextureRef>,
    /// Whether it is in the display list that was encoded last.
    shown: bool,
}

/// Why an image is not shown.
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum FailureKind {
    /// It does not exist or did not load.
    Missing,
    /// The texture of the game is of a kind that documents cannot show.
    Unfit,
}

struct Failure {
    id: ImageId,
    kind: FailureKind,
    message: String,
}

impl UiInstance {
    /// The game's textures in the display list.
    pub(in crate::plugin) fn game_images(
        &self,
    ) -> impl Iterator<Item = (ImageId, TextureRef)> + '_ {
        self.images.iter().filter_map(|image| match &image.origin {
            Origin::Texture(game) if game.shown => Some((image.id, game.texture?)),
            _ => None,
        })
    }

    /// The image files that the document uses.
    pub(in crate::plugin) fn files(
        &self,
    ) -> impl Iterator<Item = (ImageId, AssetId<UiImage>)> + '_ {
        self.images.iter().filter_map(|image| match &image.origin {
            Origin::File(handle) => Some((image.id, handle.id())),
            _ => None,
        })
    }

    /// Whether the document is not drawn yet because some of its images load.
    pub(in crate::plugin) fn waiting_for_images(&self) -> bool {
        self.state.first_show && self.images.iter().any(|image| image.loading)
    }

    /// Lists the images that the document uses, and tells it what became of
    /// them. `file` is the HTML file.
    pub(super) fn update_images(&mut self, file: &Path, stores: &ImageStores) {
        let mut failures = Vec::new();
        self.list_images(file, &stores.server, &mut failures);
        // Computed for the first file that arrived.
        let mut painted = None;
        let mut images = mem::take(&mut self.images);
        for image in &mut images {
            failures.extend(match image.origin {
                Origin::File(_) => self.update_file(image, stores, &mut painted),
                Origin::Texture(_) => self.update_texture(image, stores),
                Origin::Nowhere => None,
            });
        }
        self.images = images;
        for failure in failures {
            self.report_failure(file, failure);
        }
    }

    /// Brings `images` up to date with what the document uses, and starts to load
    /// new files.
    fn list_images(&mut self, file: &Path, server: &AssetServer, failures: &mut Vec<Failure>) {
        let revision = self.document.images_revision();
        if self.images_revision == Some(revision) {
            return;
        }
        self.images_revision = Some(revision);
        let old = mem::take(&mut self.images);
        for used in self.document.images() {
            let image = match old.binary_search_by_key(&used.id, |image| image.id) {
                Ok(index) => old[index].clone(),
                Err(_) => new_image(used, file, server, failures),
            };
            self.images.push(image);
        }
    }

    /// Tells the document about a file that arrived, changed or failed.
    fn update_file(
        &mut self,
        image: &mut InstanceImage,
        stores: &ImageStores,
        painted: &mut Option<HashSet<ImageId>>,
    ) -> Option<Failure> {
        let Origin::File(handle) = &image.origin else {
            return None;
        };
        let Some(file) = stores.files.get(handle) else {
            if image.loading
                && let LoadState::Failed(error) = stores.server.load_state(handle.id())
            {
                image.loading = false;
                return Some(image.failure(FailureKind::Missing, error.to_string()));
            }
            return None;
        };
        if image.version == Some(file.version) {
            return None;
        }
        image.version = Some(file.version);
        image.loading = false;
        // The size can be the same, and then the display list is too. The renderer
        // must still get the new pixels.
        if painted
            .get_or_insert_with(|| painted_images(&self.document))
            .contains(&image.id)
        {
            self.encoded = None;
        }
        self.document.set_image(
            image.id,
            ImageState::Loaded {
                width: file.size.x,
                height: file.size.y,
            },
        );
        None
    }

    /// Tells the document about a texture of the game that was registered,
    /// changed or removed.
    fn update_texture(
        &mut self,
        image: &mut InstanceImage,
        stores: &ImageStores,
    ) -> Option<Failure> {
        let Origin::Texture(game) = &mut image.origin else {
            return None;
        };
        let name = &game.name;
        let entry = stores.textures.get(name);
        let version = entry.map_or(0, |entry| entry.version(self.panel.is_some()));
        if image.version == Some(version) && !image.loading {
            return None;
        }
        image.version = Some(version);
        image.loading = false;
        game.texture = None;
        if game.shown {
            self.state.revision = next_revision();
        }
        let Some(entry) = entry else {
            let message = format!("no texture is registered as \"{name}\"");
            return Some(image.failure(FailureKind::Missing, message));
        };
        let state = match entry.size {
            Some(Ok(size)) => {
                game.texture = Some(entry.texture.reference());
                ImageState::Loaded {
                    width: size.x,
                    height: size.y,
                }
            }
            Some(Err(reason)) => {
                let message = format!("the texture registered as \"{name}\" is {reason}");
                return Some(image.failure(FailureKind::Unfit, message));
            }
            None => match stores.server.load_state(entry.texture.image.id()) {
                LoadState::Failed(error) => {
                    return Some(image.failure(FailureKind::Missing, error.to_string()));
                }
                LoadState::Loading => {
                    image.loading = true;
                    ImageState::Loading
                }
                // The game may still add the image, which gives another version.
                _ => ImageState::Failed,
            },
        };
        self.document.set_image(image.id, state);
        None
    }

    /// Marks an image as failed, and logs why, once per image and kind.
    fn report_failure(&mut self, file: &Path, failure: Failure) {
        self.document.set_image(failure.id, ImageState::Failed);
        let Some(used) = self.document.image(failure.id) else {
            return;
        };
        if self.reported.len() < MAX_IMAGES
            && self.reported.insert((used.source.clone(), failure.kind))
        {
            let url = &used.source.url;
            let diagnostic = Diagnostic {
                location: used.location,
                message: format!("the image \"{url}\" is not shown: {}", failure.message),
            };
            let message = located(image_base(used, file), &diagnostic);
            warn!("{message}");
            #[cfg(test)]
            self.logged.push(message);
        }
    }

    /// Notes which textures of the game are in the display list.
    pub(super) fn note_shown_textures(&mut self) {
        let mut painted = None;
        for image in &mut self.images {
            if let Origin::Texture(game) = &mut image.origin {
                game.shown = painted
                    .get_or_insert_with(|| painted_images(&self.document))
                    .contains(&image.id);
            }
        }
    }
}

impl InstanceImage {
    fn failure(&self, kind: FailureKind, message: String) -> Failure {
        Failure {
            id: self.id,
            kind,
            message,
        }
    }
}

/// The image `used`, which the document did not use before. Starts to load it if
/// it is a file.
fn new_image(
    used: &UsedImage,
    file: &Path,
    server: &AssetServer,
    failures: &mut Vec<Failure>,
) -> InstanceImage {
    let url = &used.source.url;
    let origin = if let Some(name) = texture_name(url) {
        Origin::Texture(GameTexture {
            name: name.into(),
            texture: None,
            shown: false,
        })
    } else {
        match resolve_url(image_base(used, file), url) {
            Ok(path) => Origin::File(server.load(path)),
            Err(message) => {
                failures.push(Failure {
                    id: used.id,
                    kind: FailureKind::Missing,
                    message,
                });
                Origin::Nowhere
            }
        }
    };
    InstanceImage {
        id: used.id,
        loading: matches!(origin, Origin::File(_)),
        origin,
        version: None,
    }
}

/// The images in the display list of `document`.
fn painted_images(document: &Document) -> HashSet<ImageId> {
    let items = &document.display_list().items;
    items
        .iter()
        .filter_map(|item| match item {
            Item::Image {
                paint: Paint::Image { id, .. },
                ..
            } => Some(*id),
            _ => None,
        })
        .collect()
}

/// The file that the URL of `image` is relative to, in a document whose file
/// is `file`.
fn image_base<'a>(image: &'a UsedImage, file: &'a Path) -> &'a Path {
    match &image.source.base {
        ImageBase::Document => file,
        ImageBase::Sheet(url) => Path::new(&**url),
    }
}
