//! The renderer that the tests share.

use std::{collections::HashMap, sync::Arc};

use bevy_render::renderer::{RenderDevice, RenderQueue};

use super::document::font_env;
use crate::{
    Document, FontEnv, Fonts, ImageId,
    render::{
        encode::{self, Encoded},
        gpu::{DocumentGpu, GroupSurfaces, ImageBinding, UiGpu, upload_image},
        image::UiImage,
        text::GlyphCache,
    },
};

/// Draws documents into textures. It does what the plugin does in an app, for
/// one document at a time.
pub struct Renderer {
    /// The device to draw with.
    pub device: RenderDevice,
    /// The queue of `device`.
    pub queue: RenderQueue,
    pub(in crate::render) ui: UiGpu,
    pub(in crate::render) groups: GroupSurfaces,
    pub(in crate::render) glyphs: GlyphCache,
    /// The images by URL.
    pub(in crate::render) images: HashMap<Arc<str>, ImageBinding>,
    /// Those of `images` that the document encoded last uses.
    bindings: HashMap<ImageId, ImageBinding>,
    /// The steps of a `.input` file that `draw_case` takes before it draws.
    /// It clears them.
    #[cfg(feature = "__testing")]
    pub steps: Vec<String>,
    /// The fonts of the documents. At first this is only Ahem.
    pub fonts: Fonts,
    pub(super) layout: parley::LayoutContext<u32>,
}

impl Renderer {
    /// A renderer without images.
    pub fn new(device: RenderDevice, queue: RenderQueue) -> Self {
        let mut fonts = Fonts::default();
        fonts.load(font_test_data::AHEM).unwrap();
        Self {
            ui: UiGpu::new(&device),
            device,
            queue,
            groups: Default::default(),
            glyphs: Default::default(),
            images: Default::default(),
            bindings: Default::default(),
            #[cfg(feature = "__testing")]
            steps: Vec::new(),
            fonts,
            layout: Default::default(),
        }
    }

    /// What a document needs for an update. There is no default font family.
    pub(super) fn env(&mut self) -> FontEnv<'_> {
        FontEnv {
            default_family: "",
            ..font_env(&mut self.fonts, &mut self.layout)
        }
    }

    /// Uploads the image file `file`, which documents name by `url`.
    pub(in crate::render) fn add_image(&mut self, url: &Arc<str>, file: &[u8]) {
        let image = UiImage::decode(file, self.device.limits().max_texture_dimension_2d).unwrap();
        self.images
            .insert(url.clone(), upload_image(&self.device, &self.queue, &image));
    }

    /// Encodes the whole document.
    pub(in crate::render) fn encode(&mut self, document: &Document) -> Encoded {
        self.bindings.clear();
        for used in document.images() {
            if let Some(binding) = self.images.get(&used.source.url) {
                self.bindings.insert(used.id, binding.clone());
            }
        }
        encode::encode(document, &mut self.glyphs, true, &|id| {
            self.bindings.contains_key(&id).then_some(id)
        })
    }

    /// Brings `encoded` up to date with `document`, which has to be the one
    /// that was encoded last. Returns whether that was possible.
    pub(super) fn patch(&mut self, encoded: &mut Encoded, document: &Document) -> bool {
        encode::patch(encoded, document, &mut self.glyphs, true, &|id| {
            self.bindings.contains_key(&id).then_some(id)
        })
    }

    /// Draws into a new texture.
    pub(in crate::render) fn draw_encoded(&mut self, encoded: &mut Encoded) -> wgpu::Texture {
        let mut gpu = DocumentGpu::new(&self.device, encoded.size.into());
        self.draw_into(&mut gpu, encoded);
        gpu.view().texture().clone()
    }

    /// Uploads what changed, and draws into the texture of `gpu`.
    pub(in crate::render) fn draw_into(&mut self, gpu: &mut DocumentGpu, encoded: &mut Encoded) {
        self.upload(gpu, encoded);
        self.submit(gpu);
    }

    pub(super) fn upload(&mut self, gpu: &mut DocumentGpu, encoded: &mut Encoded) {
        self.groups.reserve(&self.device, &encoded.surfaces);
        self.ui
            .upload_glyphs(&self.device, &self.queue, &mut self.glyphs);
        gpu.upload(&self.device, &self.queue, encoded);
    }

    pub(super) fn submit(&mut self, gpu: &mut DocumentGpu) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        gpu.draw(&mut encoder, &self.ui, &self.groups, &|id| {
            self.bindings.get(&id).cloned()
        });
        self.queue.submit([encoder.finish()]);
        self.groups.end_frame();
    }
}
