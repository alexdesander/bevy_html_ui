//! Drawing the documents, in Bevy's render app.
//!
//! Every document is drawn into a texture of its own, and only again when what
//! it shows changed. The texture of a panel goes to a material of the game. The
//! textures of the screen documents are blended over the finished picture of the
//! cameras.
//!
//! What runs in a frame, in this order:
//!
//! | System | Schedule | What it does |
//! | --- | --- | --- |
//! | `upload` | `ExtractSchedule` | reads the documents from the main world, brings their changes to the GPU |
//! | `composite::release` | `Render`, before the surfaces of windows are made | lets go of the last output |
//! | `composite::prepare` | `Render`, in `PrepareViews` | redirects the cameras' output, so that the shader can read it |
//! | `draw_panels` | `RenderGraph`, before the cameras | draws the panels, for the materials that use them |
//! | `draw_screen` | `RenderGraph`, after the cameras | draws the screen documents and blends them over the output |
//!
//! The systems `save_images` and `retry_images` around Bevy's own extraction are
//! in [`textures`].

pub(super) mod composite;
mod draw;
mod upload;

use super::{DocumentSource, textures};
use crate::{
    ImageId,
    render::{
        gpu::{DocumentGpu, GroupSurfaces, ImageBinding, UiGpu, panel_image::Resolve},
        image::UiImage,
    },
};
use bevy::{
    app::SubApp, asset::AssetId, camera::NormalizedRenderTarget,
    core_pipeline::schedule::camera_driver, image::Image,
};
use bevy_ecs::{change_detection::Tick, prelude::*};
use bevy_render::{
    ExtractSchedule, Render, RenderStartup, RenderSystems,
    render_asset::AssetExtractionSystems,
    renderer::{RenderAdapter, RenderDevice, RenderGraph, RenderGraphSystems},
    view::{create_surfaces, prepare_view_attachments, prepare_view_targets},
};
use composite::Compositor;
use glam::UVec2;
use std::collections::HashMap;

/// Ordering points in the render app.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum UiRenderSystems {
    Upload,
    Panels,
    Screen,
}

pub(super) fn install(app: &mut SubApp) {
    app.add_systems(RenderStartup, startup)
        .init_resource::<textures::Undelivered>()
        .add_systems(
            ExtractSchedule,
            (
                textures::save_images.before(AssetExtractionSystems),
                textures::retry_images.after(AssetExtractionSystems),
                upload::upload.in_set(UiRenderSystems::Upload),
            ),
        )
        .add_systems(
            Render,
            (
                composite::release.before(create_surfaces),
                composite::prepare
                    .after(prepare_view_attachments)
                    .before(prepare_view_targets),
            )
                .in_set(RenderSystems::PrepareViews),
        )
        .configure_sets(
            RenderGraph,
            (
                UiRenderSystems::Panels.before(camera_driver),
                UiRenderSystems::Screen.after(camera_driver),
            )
                .in_set(RenderGraphSystems::Render),
        )
        .add_systems(
            RenderGraph,
            (
                draw::draw_panels.in_set(UiRenderSystems::Panels),
                draw::draw_screen.in_set(UiRenderSystems::Screen),
            ),
        );
}

/// Everything that the render app keeps for the documents.
#[derive(Resource)]
pub(crate) struct UiRender {
    /// When the [`RenderDevice`] that this was made with was inserted.
    pub(super) device_tick: Tick,
    pub(super) gpu: UiGpu,
    pub(super) groups: GroupSurfaces,
    documents: HashMap<Entity, Picture>,
    /// The image files that documents use.
    images: HashMap<AssetId<UiImage>, UploadedImage>,
    /// What the screen documents are shown on.
    pub(super) target: Option<NormalizedRenderTarget>,
    /// The screen documents of this frame, from the bottom to the top.
    pub(super) visible: Vec<Entity>,
    /// The panels of this frame.
    panels: Vec<Entity>,
    pub(super) compositor: Compositor,
    pub(super) resolve: Resolve,
    /// Whether the render graph ran since the last upload.
    ready: bool,
    /// Whether the device is a new one, so that the main world must encode
    /// every document again.
    reset: bool,
    /// How often a document was drawn.
    #[cfg(test)]
    pub(super) draws: usize,
    /// How often a document was uploaded.
    #[cfg(test)]
    pub(super) uploads: usize,
}

/// A document on the GPU.
struct Picture {
    source: AssetId<DocumentSource>,
    gpu: DocumentGpu,
    size: UVec2,
    /// The image that shows it, for a panel.
    panel: Option<AssetId<Image>>,
    /// The game's images in it.
    game: HashMap<ImageId, textures::TextureRef>,
    /// The image files in it.
    files: HashMap<ImageId, AssetId<UiImage>>,

    // These are numbers of the instance in the main world, as they were when the
    // picture took something over.
    /// `InstanceState::generation` at the last upload.
    generation: u64,
    /// `UiInstance::encoded_version` at the last upload.
    uploaded: u64,
    /// `InstanceState::revision` of what it shows.
    revision: u64,
    /// The `revision` that was drawn last.
    drawn: Option<u64>,

    /// How many of the game's images were not on the GPU at the last draw.
    missing: usize,
    /// Whether it was drawn or shown again in the last frame.
    shown: bool,
}

/// An image file on the GPU.
struct UploadedImage {
    /// The version of the asset.
    version: u64,
    binding: ImageBinding,
}

/// Makes the resources for a device: at the start, and again after the device
/// was lost.
fn startup(
    mut commands: Commands,
    device: Res<RenderDevice>,
    old: Option<Res<UiRender>>,
    adapter: Res<RenderAdapter>,
) {
    commands.insert_resource(UiRender {
        device_tick: device.last_changed(),
        gpu: UiGpu::new(&device),
        groups: Default::default(),
        documents: Default::default(),
        images: Default::default(),
        target: None,
        visible: Vec::new(),
        panels: Vec::new(),
        compositor: Compositor::new(&device),
        resolve: Resolve::new(
            &device,
            adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba16Float)
                .allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT),
        ),
        ready: true,
        reset: old.is_some(),
        #[cfg(test)]
        draws: 0,
        #[cfg(test)]
        uploads: 0,
    });
}

#[cfg(test)]
impl UiRender {
    pub(super) fn texture(&self, entity: Entity) -> Option<&wgpu::Texture> {
        self.documents
            .get(&entity)
            .map(|picture| picture.gpu.view().texture())
    }

    pub(super) fn has_image(&self, id: AssetId<UiImage>) -> bool {
        self.images.contains_key(&id)
    }
}
