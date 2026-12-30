//! The textures that documents and groups are drawn into.

use bevy_render::{render_resource::TextureView, renderer::RenderDevice};
use glam::UVec2;
use wgpu::TextureUsages;

use super::texture::{DOCUMENT_FORMAT, NewTexture};

/// A texture to draw into.
pub(super) struct Surface {
    pub(super) view: TextureView,
    pub(super) size: UVec2,
}

impl Surface {
    /// A surface of `size`, or as much of it as the device allows.
    pub(super) fn new(device: &RenderDevice, size: UVec2) -> Self {
        let limit = UVec2::splat(device.limits().max_texture_dimension_2d);
        let size = size.clamp(UVec2::ONE, limit);
        let texture = NewTexture {
            size,
            layers: 1,
            levels: 1,
            format: DOCUMENT_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        }
        .create(device);
        Self {
            view: texture.create_view(&Default::default()).into(),
            size,
        }
    }
}

/// After this many frames, a texture for groups that is larger than any of
/// these frames needed is dropped.
const FRAMES_UNTIL_CHECK: u32 = 120;

/// The textures that hold the pictures of groups, one for each level of
/// nesting. All documents share them, because documents are drawn one after
/// the other.
#[derive(Default)]
pub(crate) struct GroupSurfaces {
    /// The first is for groups outside of all others.
    levels: Vec<Level>,
    /// How many frames ended since the sizes were checked.
    frames: u32,
}

#[derive(Default)]
struct Level {
    surface: Option<Surface>,
    /// The largest size that was needed since the last check.
    needed: UVec2,
}

impl GroupSurfaces {
    /// The size of each texture that exists.
    #[cfg(test)]
    pub(crate) fn surfaces(&self) -> Vec<Option<(u32, u32)>> {
        self.levels
            .iter()
            .map(|level| level.surface.as_ref().map(|surface| surface.size.into()))
            .collect()
    }

    /// Makes the textures at least as large as `sizes`, which are those of an
    /// encoded document.
    pub(crate) fn reserve(&mut self, device: &RenderDevice, sizes: &[(u32, u32)]) {
        if self.levels.len() < sizes.len() {
            self.levels.resize_with(sizes.len(), Default::default);
        }
        for (Level { surface, needed }, &size) in self.levels.iter_mut().zip(sizes) {
            let limit = device.limits().max_texture_dimension_2d;
            *needed = needed.max(UVec2::from(size).min(UVec2::splat(limit)));
            let current = surface.as_ref().map_or(UVec2::ZERO, |surface| surface.size);
            if !current.cmpge(*needed).all() {
                *surface = Some(Surface::new(device, current.max(*needed)));
            }
        }
    }

    /// Ends a frame. This now and then drops textures that are too large.
    pub(crate) fn end_frame(&mut self) {
        self.frames += 1;
        if self.frames < FRAMES_UNTIL_CHECK {
            return;
        }
        self.frames = 0;
        for Level { surface, needed } in &mut self.levels {
            if surface
                .as_ref()
                .is_some_and(|surface| surface.size != *needed)
            {
                *surface = None;
            }
            *needed = UVec2::ZERO;
        }
    }

    /// The texture of the level `depth`, counted from 1.
    pub(super) fn get(&self, depth: usize) -> Option<&Surface> {
        self.levels.get(depth.checked_sub(1)?)?.surface.as_ref()
    }
}
