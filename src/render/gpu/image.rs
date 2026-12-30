//! The images that documents show.

use bevy_render::{
    render_resource::TextureView,
    renderer::{RenderDevice, RenderQueue},
};
use glam::UVec2;
use wgpu::{Origin3d, TextureUsages};

use super::texture::{DOCUMENT_FORMAT, NewTexture, write};
use crate::{UiTextureEncoding, render::image::UiImage};

/// The texture of an image and how to read it.
#[derive(Clone)]
pub(crate) struct ImageBinding {
    pub(crate) view: TextureView,
    pub(crate) encoding: UiTextureEncoding,
    pub(crate) premultiplied: bool,
    /// The size of the image in pixels. The texture can be smaller, if the
    /// device cannot hold the full size.
    pub(crate) size: UVec2,
    /// How many mip levels the texture has.
    pub(crate) mips: u32,
}

/// Uploads an image file.
pub(crate) fn upload_image(
    device: &RenderDevice,
    queue: &RenderQueue,
    image: &UiImage,
) -> ImageBinding {
    let mut size = image.size;
    let mut levels = &image.levels[..];
    // The image was decoded for the limit of the device at that time. A device
    // that replaces it can have a smaller one.
    while size.max_element() > device.limits().max_texture_dimension_2d {
        size = (size / 2).max(UVec2::ONE);
        levels = &levels[1..];
    }
    if size != image.size {
        tracing::warn!("UI image exceeds device texture limits, using a smaller mip");
    }
    let mips = levels.len() as u32;
    let texture = NewTexture {
        size,
        layers: 1,
        levels: mips,
        format: DOCUMENT_FORMAT,
        usage: TextureUsages::COPY_DST,
    }
    .create(device);
    for (level, pixels) in (0_u32..).zip(levels) {
        let size = (size >> level).max(UVec2::ONE);
        write(queue, &texture, level, Origin3d::ZERO, size, pixels);
    }
    ImageBinding {
        view: texture.create_view(&Default::default()).into(),
        size: image.size,
        mips,
        encoding: UiTextureEncoding::Srgb,
        premultiplied: true,
    }
}
