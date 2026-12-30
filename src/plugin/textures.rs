//! The game's own images in documents, named by `texture:` URLs.
//!
//! [`UiTextures`] holds them by name. Three systems follow them:
//!
//! - `track` finds out in each frame which images changed and how large they are.
//! - `save_images` and `retry_images` keep Bevy from losing an image that it did
//!   not deliver to the GPU.
//!
//! [`instance`](super::instance) gives the sizes to the documents, and
//! [`render_app`](super::render_app) draws the images.

use crate::{render::gpu::ImageBinding, revision::next_revision};
use bevy::{
    asset::{AssetEvent, AssetId, Assets, Handle, RenderAssetUsages},
    camera::{Camera, CameraOutputMode, RenderTarget},
    image::Image,
    window::RequestRedraw,
};
use bevy_ecs::prelude::*;
use bevy_render::{
    MainWorld,
    render_asset::{ExtractedAssets, RenderAssets},
    renderer::RenderDevice,
    texture::GpuImage,
};
use glam::UVec2;
use std::collections::{HashMap, HashSet};
use wgpu::{TextureFormat, TextureUsages};

/// The game's images, by the names in `url(texture:name)` and
/// `<img src="texture:name">`.
///
/// Changes before [`HtmlUiSystems::Update`](super::HtmlUiSystems::Update)
/// show in the same frame.
#[derive(Resource, Default)]
pub struct UiTextures {
    entries: HashMap<String, Entry>,
}

/// The size of an image in pixels, or why it cannot be shown.
type Size = Result<UVec2, &'static str>;

/// A registered texture.
pub(super) struct Entry {
    pub texture: UiTexture,
    /// Its size as of the last update. `None` while the image is not loaded.
    pub size: Option<Size>,
    /// The size of the image on the GPU. An image can exist only there.
    gpu_size: Option<Size>,
    /// A new number after every change that documents must show.
    version: u64,
    /// The same for a change that only panels must show. They are drawn before
    /// the cameras, so they need another draw after the last frame of a camera
    /// that renders to the image.
    panel_version: u64,
    /// Whether an active camera renders to the image.
    rendered: bool,
}

impl Entry {
    /// The number of the last change that a panel or a screen document must show.
    pub fn version(&self, panel: bool) -> u64 {
        if panel {
            self.version.max(self.panel_version)
        } else {
            self.version
        }
    }
}

impl UiTextures {
    /// Registers a texture, or replaces the one of this name.
    ///
    /// Its size in pixels is its natural size in CSS px.
    pub fn set(&mut self, name: impl Into<String>, texture: UiTexture) {
        self.entries.insert(
            name.into(),
            Entry {
                texture,
                size: None,
                gpu_size: None,
                version: next_revision(),
                panel_version: 0,
                rendered: false,
            },
        );
    }

    /// Stops showing the texture of this name.
    pub fn remove(&mut self, name: &str) {
        self.entries.remove(name);
    }

    /// Draws the documents that show this name again. Call it after a render
    /// pass of the game wrote to the image.
    ///
    /// Changes of the Bevy image, and active cameras that render to it, are
    /// noticed without this.
    pub fn mark_changed(&mut self, name: &str) {
        if let Some(entry) = self.entries.get_mut(name) {
            entry.version = next_revision();
        }
    }

    pub(super) fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.get(name)
    }

    /// Notes the size of each image on the GPU. Returns whether the next update
    /// must read one of them.
    pub(super) fn record_sizes(
        &mut self,
        images: &RenderAssets<GpuImage>,
        device: &RenderDevice,
    ) -> bool {
        let mut changed = false;
        for entry in self.entries.values_mut() {
            let size = images
                .get(&entry.texture.image)
                .map(|image| gpu_size(image, device));
            changed |= entry.gpu_size != size && entry.size != size;
            entry.gpu_size = size;
        }
        changed
    }
}

/// A game image and how its colors are stored.
#[derive(Clone, Debug)]
pub struct UiTexture {
    /// A 2D color image that a filtering sampler can read, with one sample per
    /// texel.
    pub image: Handle<Image>,
    /// What its values are when a shader reads them.
    pub encoding: UiTextureEncoding,
    /// Whether its colors are multiplied by their alpha.
    pub premultiplied: bool,
}

impl UiTexture {
    /// An image with premultiplied alpha, whose encoding follows from the format
    /// of its GPU view.
    pub fn new(image: Handle<Image>) -> Self {
        Self {
            image,
            encoding: UiTextureEncoding::Auto,
            premultiplied: true,
        }
    }

    pub(super) fn reference(&self) -> TextureRef {
        TextureRef {
            id: self.image.id(),
            encoding: self.encoding,
            premultiplied: self.premultiplied,
        }
    }
}

/// A [`UiTexture`] without a handle: a hidden document must not keep an image
/// alive that is no longer registered.
#[derive(Clone, Copy)]
pub(super) struct TextureRef {
    pub id: AssetId<Image>,
    encoding: UiTextureEncoding,
    premultiplied: bool,
}

impl TextureRef {
    /// What the shader needs to draw `image`. `None` if it cannot be shown.
    pub(super) fn binding(&self, image: &GpuImage, device: &RenderDevice) -> Option<ImageBinding> {
        let view = image.texture_view_descriptor.as_ref();
        Some(ImageBinding {
            view: image.texture_view.clone(),
            size: gpu_size(image, device).ok()?,
            mips: view.and_then(|v| v.mip_level_count).unwrap_or_else(|| {
                image.texture.mip_level_count() - view.map_or(0, |v| v.base_mip_level)
            }),
            encoding: self.encoding.resolve(image.view_format()),
            premultiplied: self.premultiplied,
        })
    }
}

/// How the shader reads colors from a game texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiTextureEncoding {
    /// Linear for sRGB and floating-point formats, sRGB-encoded otherwise.
    Auto,
    /// Linear values, including those decoded by the GPU from an sRGB format.
    Linear,
    /// sRGB-encoded values, such as PNG bytes in a UNORM texture.
    Srgb,
}

impl UiTextureEncoding {
    // The flags with which `render::gpu` tells the shader about an image.

    /// The image is one of the game's.
    pub(crate) const GAME: u32 = 1;
    /// Its values are linear.
    pub(crate) const LINEAR: u32 = 2;
    /// Its colors are not multiplied by their alpha.
    pub(crate) const STRAIGHT: u32 = 4;

    /// What `Auto` means for an image of this format. Other values stay.
    pub(super) fn resolve(self, format: TextureFormat) -> Self {
        use TextureFormat::*;
        if self != Self::Auto {
            self
        } else if format.is_srgb()
            || matches!(
                format,
                R16Float
                    | Rg16Float
                    | Rgba16Float
                    | R32Float
                    | Rg32Float
                    | Rgba32Float
                    | Rgb9e5Ufloat
                    | Rg11b10Ufloat
                    | Bc6hRgbUfloat
                    | Bc6hRgbFloat
                    | Astc {
                        channel: wgpu::AstcChannel::Hdr,
                        ..
                    }
            )
        {
            Self::Linear
        } else {
            Self::Srgb
        }
    }
}

fn gpu_size(image: &GpuImage, device: &RenderDevice) -> Size {
    size(
        &image.texture_descriptor,
        image.texture_view_descriptor.as_ref(),
        device,
    )
}

/// The size of the texture that a view shows, or why it cannot be shown.
fn size(
    desc: &wgpu::TextureDescriptor,
    view: Option<&wgpu::TextureViewDescriptor>,
    device: &RenderDevice,
) -> Size {
    let format = view.and_then(|v| v.format).unwrap_or(desc.format);
    if desc.dimension != wgpu::TextureDimension::D2 {
        return Err("not two-dimensional");
    }
    if desc.size.depth_or_array_layers != 1
        || view
            .and_then(|v| v.dimension)
            .is_some_and(|d| d != wgpu::TextureViewDimension::D2)
    {
        return Err("an array or a cube");
    }
    if desc.sample_count != 1 {
        return Err("multisampled");
    }
    if format.is_depth_stencil_format() {
        return Err("a depth or stencil texture");
    }
    if !view
        .and_then(|v| v.usage)
        .unwrap_or(desc.usage)
        .contains(TextureUsages::TEXTURE_BINDING)
        || format.sample_type(None, Some(device.features()))
            != Some(wgpu::TextureSampleType::Float { filterable: true })
    {
        return Err("not sampleable with a filtering sampler");
    }
    let level = view.map_or(0, |v| v.base_mip_level);
    let size = desc.mip_level_size(level).ok_or("missing its base level")?;
    Ok(UVec2::new(size.width, size.height))
}

/// Gives a new version to each texture whose content or size changed.
pub(super) fn track(
    mut textures: ResMut<UiTextures>,
    images: Res<Assets<Image>>,
    mut events: MessageReader<AssetEvent<Image>>,
    cameras: Query<(&Camera, &RenderTarget)>,
    device: Res<RenderDevice>,
    mut redraw: MessageWriter<RequestRedraw>,
    mut changed: Local<HashSet<AssetId<Image>>>,
) {
    if textures.entries.is_empty() {
        events.clear();
        return;
    }
    changed.clear();
    for event in events.read() {
        if let AssetEvent::Modified { id } | AssetEvent::Added { id } = event {
            changed.insert(*id);
        }
    }
    for entry in textures.bypass_change_detection().entries.values_mut() {
        let id = entry.texture.image.id();
        let current = images
            .get(id)
            .map(|image| {
                if !image.asset_usage.contains(RenderAssetUsages::RENDER_WORLD) {
                    return Err("only in the main world");
                }
                size(
                    &image.texture_descriptor,
                    image.texture_view_descriptor.as_ref(),
                    &device,
                )
            })
            .or(entry.gpu_size);
        let is_rendered = cameras.iter().any(|(camera, target)| {
            camera.is_active
                && !matches!(camera.output_mode, CameraOutputMode::Skip)
                && target.as_image().is_some_and(|image| image.id() == id)
        });
        let was_rendered = std::mem::replace(&mut entry.rendered, is_rendered);
        if current != entry.size
            || (matches!(current, Some(Ok(_))) && (is_rendered || changed.contains(&id)))
        {
            entry.version = next_revision();
            entry.size = current;
        }
        if was_rendered && !is_rendered {
            entry.panel_version = next_revision();
        } else if is_rendered && !was_rendered {
            // A panel shows the camera's first picture in the next frame.
            redraw.write(RequestRedraw);
        }
    }
}

/// The images that Bevy extracted and did not bring to the GPU yet.
///
/// Bevy clears its list of extracted images in every extraction, also when the
/// render schedule did not run in between. These images would be lost.
#[derive(Resource, Default)]
pub(super) struct Undelivered(Vec<(AssetId<Image>, Image)>);

/// Takes the images that are left of the last extraction, before Bevy clears
/// the list.
pub(super) fn save_images(
    mut pending: ResMut<Undelivered>,
    mut images: ResMut<ExtractedAssets<GpuImage>>,
) {
    std::mem::swap(&mut pending.0, &mut images.extracted);
}

/// Puts the saved images of [`UiTextures`] back into Bevy's list, unless they
/// were removed or extracted again.
pub(super) fn retry_images(
    main: Res<MainWorld>,
    mut pending: ResMut<Undelivered>,
    mut images: ResMut<ExtractedAssets<GpuImage>>,
) {
    if pending.0.is_empty() {
        return;
    }
    let registered: HashSet<_> = main
        .resource::<UiTextures>()
        .entries
        .values()
        .map(|entry| entry.texture.image.id())
        .collect();
    for (id, image) in pending.0.drain(..) {
        if registered.contains(&id) && !images.removed.contains(&id) && images.added.insert(id) {
            images.extracted.push((id, image));
        }
    }
}

/// The name in a `texture:<name>` URL. `None` for any other URL.
pub(super) fn texture_name(url: &str) -> Option<&str> {
    let (scheme, name) = url.trim_ascii().split_once(':')?;
    scheme.eq_ignore_ascii_case("texture").then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_url_names_what_follows_the_colon_and_other_urls_name_no_texture() {
        for (url, name) in [
            ("texture:map", Some("map")),
            (
                "  TEXTURE:Mini map/1%20?a#b:c\n",
                Some("Mini map/1%20?a#b:c"),
            ),
            ("texture:", Some("")),
            ("texture:über", Some("über")),
            ("texture", None),
            ("textures:map", None),
            ("a/texture:map", None),
            ("http://texture:80", None),
            ("", None),
        ] {
            assert_eq!(texture_name(url), name, "{url}");
        }
    }
}
