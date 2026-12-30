//! Creates textures and writes to them.

use bevy_render::renderer::{RenderDevice, RenderQueue};
use glam::UVec2;
use wgpu::*;

/// The format of the textures that documents and groups are drawn into. They
/// hold sRGB-encoded values, because browsers blend those.
pub(super) const DOCUMENT_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

/// A texture to create. Shaders can always read it.
pub(super) struct NewTexture {
    pub(super) size: UVec2,
    pub(super) layers: u32,
    pub(super) levels: u32,
    pub(super) format: TextureFormat,
    /// What it is used for besides.
    pub(super) usage: TextureUsages,
}

impl NewTexture {
    pub(super) fn create(self, device: &RenderDevice) -> Texture {
        device.wgpu_device().create_texture(&TextureDescriptor {
            label: Some("UI"),
            size: Extent3d {
                width: self.size.x,
                height: self.size.y,
                depth_or_array_layers: self.layers,
            },
            mip_level_count: self.levels,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: self.format,
            usage: self.usage | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }
}

/// Writes `pixels`, which are `size` without gaps, to the place `origin` of a
/// mip level.
pub(super) fn write(
    queue: &RenderQueue,
    texture: &Texture,
    level: u32,
    origin: Origin3d,
    size: UVec2,
    pixels: &[u8],
) {
    queue.write_texture(
        TexelCopyTextureInfo {
            mip_level: level,
            origin,
            ..texture.as_image_copy()
        },
        pixels,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some((pixels.len() / size.y as usize) as u32),
            rows_per_image: None,
        },
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
    );
}
