//! Tables: arrays that shaders read by index.
//!
//! WebGL2 has no storage buffers, so a table is a texture of unsigned
//! integers. An entry takes one or more texels, from left to right and then
//! from top to bottom. A texel holds four words.

use std::ops::Range;

use bevy_render::{
    render_resource::TextureView,
    renderer::{RenderDevice, RenderQueue},
};
use bytemuck::NoUninit;
use glam::UVec2;
use wgpu::*;

use super::texture::{NewTexture, write};

const TEXEL_BYTES: usize = 16;

/// How many words the largest table on `device` holds.
pub(super) fn table_capacity(device: &RenderDevice) -> usize {
    device
        .limits()
        .max_texture_dimension_2d
        .saturating_pow(2)
        .saturating_mul(4) as usize
}

pub(super) struct Table {
    texture: Texture,
    pub(super) view: TextureView,
}

impl Table {
    pub(super) fn new(device: &RenderDevice) -> Self {
        Self::with_size(device, UVec2::new(256, 1))
    }

    fn with_size(device: &RenderDevice, size: UVec2) -> Self {
        let texture = NewTexture {
            size,
            layers: 1,
            levels: 1,
            format: TextureFormat::Rgba32Uint,
            usage: TextureUsages::COPY_DST | TextureUsages::COPY_SRC,
        }
        .create(device);
        Self {
            view: texture.create_view(&Default::default()).into(),
            texture,
        }
    }

    /// Writes the entries `ranges` of `values`. The table has the other ones
    /// already. Values that do not fit are left out.
    ///
    /// Only whole rows are written, except for the last one. Returns how many
    /// bytes that were.
    pub(super) fn upload<T: NoUninit>(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        values: &[T],
        ranges: &[Range<usize>],
    ) -> usize {
        if ranges.is_empty() || values.is_empty() {
            return 0;
        }
        let bytes = bytemuck::cast_slice::<T, u8>(values);
        let size = self.size_for(device, bytes.len());
        if size.x != self.texture.width() || size.y > self.texture.height() {
            let keep = ranges[0] != (0..values.len());
            self.grow(device, queue, size, keep);
        }
        let row_bytes = size.x as usize * TEXEL_BYTES;
        let mut written = 0;
        // Two ranges can share a row, which is written only once.
        let mut next_row = 0;
        for range in ranges {
            let first = next_row.max(range.start * size_of::<T>() / row_bytes);
            let end = (range.end.min(values.len()) * size_of::<T>())
                .div_ceil(row_bytes)
                .min(size.y as usize);
            if first < end {
                written += self.write_rows(queue, bytes, first..end);
                next_row = end;
            }
        }
        written
    }

    /// The width that the texture needs for `bytes` bytes, and the number of
    /// rows that they take.
    fn size_for(&self, device: &RenderDevice, bytes: usize) -> UVec2 {
        let limit = device.limits().max_texture_dimension_2d;
        let texels = bytes.div_ceil(TEXEL_BYTES);
        let width = self
            .texture
            .width()
            .max(texels.div_ceil(limit as usize).next_power_of_two() as u32)
            .min(limit);
        let height = (texels.div_ceil(width as usize) as u32).min(limit);
        UVec2::new(width, height)
    }

    /// Moves to a texture of at least `size`. With `keep`, it takes over all
    /// texels.
    fn grow(&mut self, device: &RenderDevice, queue: &RenderQueue, size: UVec2, keep: bool) {
        let limit = device.limits().max_texture_dimension_2d;
        // Grows by doubling, so that a table that grows often is seldom copied.
        let height = size.y.next_power_of_two().min(limit);
        let larger = Self::with_size(device, UVec2::new(size.x, height));
        if keep {
            let mut encoder = device.create_command_encoder(&Default::default());
            self.copy_to(&mut encoder, &larger);
            queue.submit([encoder.finish()]);
        }
        *self = larger;
    }

    /// Copies all texels to `larger`. If its rows are longer, the texels move
    /// to other rows.
    fn copy_to(&self, encoder: &mut CommandEncoder, larger: &Self) {
        let source = &self.texture;
        let target = &larger.texture;
        if source.width() == target.width() {
            encoder.copy_texture_to_texture(
                source.as_image_copy(),
                target.as_image_copy(),
                source.size(),
            );
            return;
        }
        let mut to = Origin3d::ZERO;
        for y in 0..source.height() {
            let mut x = 0;
            while x < source.width() {
                let width = (source.width() - x).min(target.width() - to.x);
                encoder.copy_texture_to_texture(
                    TexelCopyTextureInfo {
                        origin: Origin3d { x, y, z: 0 },
                        ..source.as_image_copy()
                    },
                    TexelCopyTextureInfo {
                        origin: to,
                        ..target.as_image_copy()
                    },
                    Extent3d {
                        width,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
                x += width;
                to.x += width;
                if to.x == target.width() {
                    to.x = 0;
                    to.y += 1;
                }
            }
        }
    }

    /// Writes some rows of the table, which holds `bytes` as a whole. Returns
    /// how many bytes were written.
    fn write_rows(&self, queue: &RenderQueue, bytes: &[u8], rows: Range<usize>) -> usize {
        let width = self.texture.width();
        let row_bytes = width as usize * TEXEL_BYTES;
        let at_row = |row: usize| Origin3d {
            x: 0,
            y: row as u32,
            z: 0,
        };
        let mut written = 0;
        // The last row of the table can be incomplete.
        let full_end = rows.end.min(bytes.len() / row_bytes);
        if rows.start < full_end {
            let size = UVec2::new(width, (full_end - rows.start) as u32);
            let full = &bytes[rows.start * row_bytes..full_end * row_bytes];
            write(queue, &self.texture, 0, at_row(rows.start), size, full);
            written += full.len();
        }
        if full_end < rows.end {
            let rest = &bytes[full_end * row_bytes..];
            let mut texels = vec![0; rest.len().next_multiple_of(TEXEL_BYTES)];
            texels[..rest.len()].copy_from_slice(rest);
            let size = UVec2::new((texels.len() / TEXEL_BYTES) as u32, 1);
            write(queue, &self.texture, 0, at_row(full_end), size, &texels);
            written += texels.len();
        }
        written
    }
}
