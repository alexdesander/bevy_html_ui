use crate::plugin::instance::Screen;
use bevy::{
    app::App,
    asset::{Assets, Handle},
    camera::RenderTarget,
    image::Image,
};
use bevy_ecs::prelude::*;
use glam::UVec2;

/// The image that stands in for the window: documents of the screen are laid out
/// for it, and tests read it back.
#[derive(Resource)]
pub(crate) struct Target {
    pub(crate) handle: Handle<Image>,
    /// The size that documents are laid out for, in physical pixels.
    pub(crate) size: UVec2,
    pub(crate) scale: f32,
    /// The camera that draws into the image.
    pub(crate) camera: Entity,
}

impl Target {
    /// What the plugin sees in place of the window.
    pub(crate) fn screen(&self) -> Screen {
        Screen {
            size: self.size,
            scale: self.scale,
            target: RenderTarget::Image(self.handle.clone().into()).normalize(None),
        }
    }
}

/// Creates an image that cameras can draw into and tests can read back.
pub(crate) fn target_image(app: &mut App, width: u32, height: u32) -> Handle<Image> {
    let mut image =
        Image::new_target_texture(width, height, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= wgpu::TextureUsages::COPY_SRC;
    app.world_mut().resource_mut::<Assets<Image>>().add(image)
}

/// Gives the [`Target`] a new size. The next frame sees it.
pub(crate) fn resize(app: &mut App, width: u32, height: u32) {
    let handle = target_image(app, width, height);
    let mut target = app.world_mut().resource_mut::<Target>();
    target.size = UVec2::new(width, height);
    target.handle = handle.clone();
    let camera = target.camera;
    app.world_mut()
        .entity_mut(camera)
        .insert(RenderTarget::Image(handle.into()));
}
