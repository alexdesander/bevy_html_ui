//! Copies textures to buffers that the CPU can read.

use bevy_render::renderer::{RenderDevice, RenderQueue};

/// Copies the full size of `texture`, which has 4 bytes a pixel. Returns the
/// buffer, which is not mapped yet, and the number of bytes from one row to
/// the next.
pub fn readback(
    device: &RenderDevice,
    queue: &RenderQueue,
    texture: &wgpu::Texture,
) -> (wgpu::Buffer, usize) {
    readback_level(device, queue, texture, 0)
}

/// Copies one mip level of `texture`, as [`readback`] does.
pub fn readback_level(
    device: &RenderDevice,
    queue: &RenderQueue,
    texture: &wgpu::Texture,
    level: u32,
) -> (wgpu::Buffer, usize) {
    let size = texture.size().mip_level_size(level, texture.dimension());
    let stride = RenderDevice::align_copy_bytes_per_row(size.width as usize * 4);
    let buffer = device.wgpu_device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("picture"),
        size: stride as u64 * u64::from(size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            mip_level: level,
            ..texture.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride as u32),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    (buffer, stride)
}
