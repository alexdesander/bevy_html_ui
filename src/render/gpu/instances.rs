//! Vertex buffers of instances.

use std::ops::Range;

use bevy_render::renderer::{RenderDevice, RenderQueue};
use bytemuck::NoUninit;
use wgpu::*;

/// A buffer of quads or glyphs. It grows as needed.
#[derive(Default)]
pub(super) struct Instances {
    /// `None` before the first instance.
    buffer: Option<Buffer>,
    /// How many instances the buffer holds.
    count: u32,
}

impl Instances {
    /// Writes the instances `ranges` of `values`. The buffer has the other
    /// ones already. Instances that do not fit are left out.
    ///
    /// Returns how many bytes were written.
    pub(super) fn upload<T: NoUninit>(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        values: &[T],
        ranges: &[Range<usize>],
    ) -> usize {
        let stride = size_of::<T>() as u64;
        let count = (values.len() as u64).min(device.limits().max_buffer_size / stride);
        self.count = count as u32;
        if count == 0 {
            return 0;
        }
        let keep = ranges.first() != Some(&(0..values.len()));
        let buffer = self.reserve(device, queue, count * stride, keep);
        let mut written = 0;
        for range in ranges {
            let end = range.end.min(count as usize);
            if range.start < end {
                let bytes = bytemuck::cast_slice(&values[range.start..end]);
                queue.write_buffer(buffer, range.start as u64 * stride, bytes);
                written += bytes.len();
            }
        }
        written
    }

    /// The buffer, with room for at least `size` bytes. If it has to grow, it
    /// takes over what it held if `keep` is set.
    fn reserve(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        size: u64,
        keep: bool,
    ) -> &Buffer {
        let old = self.buffer.take();
        let buffer = match old {
            Some(old) if old.size() >= size => old,
            old => {
                let larger = device.wgpu_device().create_buffer(&BufferDescriptor {
                    label: Some("UI instances"),
                    size: size
                        .next_power_of_two()
                        .min(device.limits().max_buffer_size),
                    usage: BufferUsages::VERTEX | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                });
                if let Some(old) = old.filter(|_| keep) {
                    let mut encoder = device.create_command_encoder(&Default::default());
                    encoder.copy_buffer_to_buffer(&old, 0, &larger, 0, old.size());
                    queue.submit([encoder.finish()]);
                }
                larger
            }
        };
        self.buffer.insert(buffer)
    }

    /// Draws the instances `range`, which are of the type `T`. Those that did
    /// not fit into the buffer are left out.
    pub(super) fn draw<T>(&self, pass: &mut RenderPass, range: &Range<u32>) {
        let end = range.end.min(self.count);
        if range.start >= end {
            return;
        }
        let Some(buffer) = &self.buffer else {
            return;
        };
        // WebGL2 cannot start at an instance other than the first, so the
        // buffer is bound from the first one on.
        let offset = u64::from(range.start) * size_of::<T>() as u64;
        pass.set_vertex_buffer(0, buffer.slice(offset..));
        pass.draw(0..4, 0..end - range.start);
    }
}
