//! The pages of the glyph atlas, which hold bitmap glyphs.

use bevy_render::{
    render_resource::TextureView,
    renderer::{RenderDevice, RenderQueue},
};
use glam::UVec2;
use wgpu::*;

use super::texture::{NewTexture, write};
use crate::render::glyph::{ATLAS_MIP_LEVELS, ATLAS_PAGE_SIZE, Atlas, AtlasUpload};

/// An array texture with one layer for each page.
pub(super) struct Pages {
    texture: Texture,
    pub(super) view: TextureView,
}

impl Pages {
    pub(super) fn new(device: &RenderDevice, layers: u32) -> Self {
        let texture = NewTexture {
            size: UVec2::splat(ATLAS_PAGE_SIZE),
            layers,
            levels: ATLAS_MIP_LEVELS,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
        }
        .create(device);
        Self {
            view: texture.create_view(&Default::default()).into(),
            texture,
        }
    }

    /// Writes the glyphs that are new in `atlas`.
    pub(super) fn upload(&mut self, device: &RenderDevice, queue: &RenderQueue, atlas: &mut Atlas) {
        if atlas.page_count() > self.texture.depth_or_array_layers() {
            self.grow(device, queue, atlas.page_count().next_power_of_two());
        }
        for AtlasUpload {
            page,
            level,
            x,
            y,
            width,
            height,
            pixels,
        } in atlas.drain_uploads()
        {
            let origin = Origin3d { x, y, z: page };
            let size = UVec2::new(width, height);
            write(queue, &self.texture, level, origin, size, &pixels);
        }
    }

    /// Moves to a texture with more layers, and keeps what the pages hold.
    fn grow(&mut self, device: &RenderDevice, queue: &RenderQueue, layers: u32) {
        let larger = Self::new(device, layers);
        let mut encoder = device.create_command_encoder(&Default::default());
        for mip_level in 0..ATLAS_MIP_LEVELS {
            let side = ATLAS_PAGE_SIZE >> mip_level;
            encoder.copy_texture_to_texture(
                TexelCopyTextureInfo {
                    mip_level,
                    ..self.texture.as_image_copy()
                },
                TexelCopyTextureInfo {
                    mip_level,
                    ..larger.texture.as_image_copy()
                },
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: self.texture.depth_or_array_layers(),
                },
            );
        }
        queue.submit([encoder.finish()]);
        *self = larger;
    }
}
