//! Reading the documents from the main world and bringing their changes to the
//! GPU, while Bevy extracts.
//!
//! The way back also goes through here: the instances learn what the last frame
//! drew.

use super::{Picture, UiRender, UploadedImage};
use crate::{
    plugin::{
        DocumentSource, UiDocument, UiInstance, UiTextures,
        instance::{InstanceState, Screen, documents_from_top},
    },
    render::{
        gpu::{DocumentGpu, panel_image::panel_image, upload_image},
        image::UiImage,
        text::GlyphCache,
    },
};
use bevy::{
    asset::{AssetId, Assets},
    image::Image,
    window::RequestRedraw,
};
use bevy_ecs::prelude::*;
use bevy_render::{
    MainWorld,
    render_asset::RenderAssets,
    renderer::{RenderDevice, RenderQueue},
    texture::GpuImage,
};
use std::{collections::HashMap, mem};

pub(super) fn upload(
    mut main: ResMut<MainWorld>,
    render: Option<ResMut<UiRender>>,
    device: Option<Res<RenderDevice>>,
    queue: Option<Res<RenderQueue>>,
    mut images: ResMut<RenderAssets<GpuImage>>,
) {
    let (Some(mut render), Some(device), Some(queue)) = (render, device, queue) else {
        return;
    };
    let render = &mut *render;
    if !render.belongs_to(&device) {
        return;
    }
    // Extraction goes on with the old device after the renderer stopped.
    if !mem::take(&mut render.ready) {
        return;
    }
    add_panel_images(&mut main, &device, &mut images);
    if main
        .resource_mut::<UiTextures>()
        .bypass_change_detection()
        .record_sizes(&images, &device)
    {
        main.write_message(RequestRedraw);
    }
    if mem::take(&mut render.reset) {
        invalidate_documents(&mut main);
        return;
    }
    render.target = main.resource::<Screen>().target.clone();
    render.visible.clear();
    render.panels.clear();
    render
        .documents
        .retain(|&entity, picture| picture.report(&mut main, entity));
    let from_top = documents_from_top(&mut main);
    main.resource_scope(|main, files: Mut<Assets<UiImage>>| {
        render.images.retain(|&id, _| files.contains(id));
        for entity in from_top.into_iter().rev() {
            render.upload_document(main, entity, &files, &device, &queue);
        }
    });
    render
        .gpu
        .upload_glyphs(&device, &queue, &mut main.resource_mut::<GlyphCache>());
}

/// Makes the image of each new panel, so that the game's materials can bind it
/// before it is drawn.
fn add_panel_images(
    main: &mut World,
    device: &RenderDevice,
    images: &mut ResMut<RenderAssets<GpuImage>>,
) {
    let mut query = main.query_filtered::<&UiInstance, With<UiDocument>>();
    for instance in query.iter(main) {
        if let Some((id, size)) = instance.panel_image()
            && size.min_element() > 0
            && images.get(id).is_none()
        {
            images.insert(id, panel_image(device, size));
        }
    }
}

/// Has every document encoded again, for a new device.
fn invalidate_documents(main: &mut World) {
    *main.resource_mut::<GlyphCache>() = GlyphCache::default();
    let mut query = main.query::<&mut UiInstance>();
    for mut instance in query.iter_mut(main) {
        instance.bypass_change_detection().invalidate();
    }
    main.write_message(RequestRedraw);
}

impl UiRender {
    /// Whether this was made with `device`.
    ///
    /// The ids of wgpu devices can repeat after a recovery, so the tick decides
    /// too.
    fn belongs_to(&self, device: &Res<RenderDevice>) -> bool {
        self.gpu.device.wgpu_device() == device.wgpu_device()
            && !(device.is_changed() && self.device_tick != device.last_changed())
    }

    /// Adds the document on `entity` to those of this frame, and uploads what
    /// changed in it.
    fn upload_document(
        &mut self,
        main: &mut World,
        entity: Entity,
        files: &Assets<UiImage>,
        device: &RenderDevice,
        queue: &RenderQueue,
    ) {
        let source = main.get::<UiDocument>(entity).unwrap().source.id();
        let mut instance = main.get_mut::<UiInstance>(entity).unwrap();
        let instance = instance.bypass_change_detection();
        let panel = instance.panel_image().map(|(id, _)| id);
        if instance.state.size.min_element() == 0 {
            return;
        }
        if instance.encoded.is_none() || instance.waiting_for_images() {
            // After a reload the old picture stays until the images of the new
            // tree are there. A panel's image keeps it without a draw.
            let was_drawn = self
                .documents
                .get(&entity)
                .is_some_and(|picture| picture.drawn.is_some());
            if panel.is_none() && was_drawn {
                self.visible.push(entity);
            }
            return;
        }
        let picture = self
            .documents
            .entry(entity)
            .or_insert_with(|| Picture::new(device, source, panel, &instance.state));
        if panel.is_some() {
            self.panels.push(entity);
        } else {
            self.visible.push(entity);
        }
        if picture.revision != instance.state.revision {
            picture.revision = instance.state.revision;
            picture.game.clear();
            picture.game.extend(instance.game_images());
        }
        if picture.uploaded != instance.encoded_version {
            picture.upload_files(instance, files, &mut self.images, device, queue);
            picture
                .gpu
                .upload(device, queue, instance.encoded.as_mut().unwrap());
            picture.generation = instance.state.generation;
            picture.uploaded = instance.encoded_version;
            #[cfg(test)]
            {
                self.uploads += 1;
            }
        }
        if picture.drawn != Some(picture.revision) || !picture.game.is_empty() {
            self.groups
                .reserve(device, &instance.encoded.as_ref().unwrap().surfaces);
        }
    }
}

impl Picture {
    fn new(
        device: &RenderDevice,
        source: AssetId<DocumentSource>,
        panel: Option<AssetId<Image>>,
        state: &InstanceState,
    ) -> Self {
        Self {
            source,
            gpu: DocumentGpu::new(device, state.size),
            size: state.size,
            panel,
            game: Default::default(),
            files: Default::default(),
            generation: state.generation,
            uploaded: 0,
            revision: 0,
            drawn: None,
            missing: 0,
            shown: false,
        }
    }

    /// Tells the instance on `entity` what the last frame drew.
    ///
    /// Returns whether the picture can be used again. It cannot if the document
    /// is gone, or shows another source, or has another size or panel image.
    fn report(&mut self, main: &mut World, entity: Entity) -> bool {
        let Some(document) = main.get::<UiDocument>(entity) else {
            return false;
        };
        if document.source.id() != self.source {
            return false;
        }
        let Some(mut instance) = main.get_mut::<UiInstance>(entity) else {
            return false;
        };
        let instance = instance.bypass_change_detection();
        let panel = instance.panel_image().map(|(id, _)| id);
        let state = &mut instance.state;
        if state.size != self.size || panel != self.panel {
            return false;
        }
        if state.generation == self.generation {
            state.drawn = self.drawn;
            if self.drawn.is_some() {
                state.first_show = false;
            }
        }
        state.shows = mem::take(&mut self.shown);
        true
    }

    /// Lists the image files of `instance`, and uploads those that are new or
    /// changed.
    fn upload_files(
        &mut self,
        instance: &UiInstance,
        files: &Assets<UiImage>,
        uploaded: &mut HashMap<AssetId<UiImage>, UploadedImage>,
        device: &RenderDevice,
        queue: &RenderQueue,
    ) {
        self.files.clear();
        for (id, file) in instance.files() {
            let Some(image) = files.get(file) else {
                continue;
            };
            if uploaded
                .get(&file)
                .is_none_or(|known| known.version != image.version)
            {
                let known = UploadedImage {
                    version: image.version,
                    binding: upload_image(device, queue, image),
                };
                uploaded.insert(file, known);
            }
            self.files.insert(id, file);
        }
    }
}
