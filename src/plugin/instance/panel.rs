//! The image that a world panel is drawn into.

use bevy::{
    asset::{Assets, Handle},
    image::Image,
};
use glam::UVec2;

/// The image of a world panel. The main world only reserves its handle. The
/// render app makes the texture.
pub(super) struct Panel {
    pub(super) handle: Handle<Image>,
    /// The size in texels. Zero until the first update.
    pub(super) size: UVec2,
    scale: f32,
    /// Whether the size that the game asked for was clamped, which is logged once.
    pub(super) clamped: bool,
}

impl Panel {
    pub(super) fn new(images: &Assets<Image>) -> Self {
        Self {
            handle: images.reserve_handle(),
            size: UVec2::ZERO,
            scale: 1.,
            clamped: false,
        }
    }

    /// Gives the panel another image if the size or scale is another.
    ///
    /// A hidden panel keeps its last picture, also through a change of size.
    pub(super) fn resize(
        &mut self,
        size: UVec2,
        scale: f32,
        visible: bool,
        images: &Assets<Image>,
    ) {
        let is_new = self.size == UVec2::ZERO;
        let changed = self.size != size || self.scale != scale;
        if !is_new && !(visible && changed) {
            return;
        }
        if !is_new {
            self.handle = images.reserve_handle();
        }
        self.size = size;
        self.scale = scale;
    }
}
