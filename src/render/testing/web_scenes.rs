//! Documents that only the browser suite draws.

use std::collections::HashMap;

use glam::UVec2;

use super::{
    Renderer,
    document::{document, font_env},
    replay::replay,
};
use crate::{
    ImageState,
    limits::{MAX_BOX_DEPTH, MAX_DEPTH},
    plugin::fonts::{FontFile, Fonts, RegisteredFont},
    render::gpu::panel_image::{Resolve, panel_image},
};

impl Renderer {
    /// Draws the document `html` after the steps in `steps`. `sheets` and
    /// `images` are the files that it uses, by path. The size of `viewport` is
    /// in CSS px.
    pub fn draw_case(
        &mut self,
        html: &str,
        sheets: &HashMap<String, String>,
        images: &HashMap<String, Vec<u8>>,
        viewport: (f32, f32),
        scale: f32,
    ) -> wgpu::Texture {
        let mut doc = document(html, sheets, viewport, scale);
        doc.update_styles();
        self.images.clear();
        for used in doc.images().cloned().collect::<Vec<_>>() {
            let url = &used.source.url;
            let state = if let Some(file) = images.get(url.as_ref()) {
                self.add_image(url, file);
                let size = self.images[url].size;
                ImageState::Loaded {
                    width: size.x,
                    height: size.y,
                }
            } else {
                ImageState::Failed
            };
            doc.set_image(used.id, state);
        }
        doc.update(&mut self.env());
        let mut encoded = self.encode(&doc);
        if !self.steps.is_empty() {
            let steps = std::mem::take(&mut self.steps);
            replay("picture", &steps, &mut doc, &mut self.env()).unwrap();
            if !self.patch(&mut encoded, &doc) {
                encoded = self.encode(&doc);
            }
        }
        self.draw_encoded(&mut encoded)
    }

    /// Draws a panel of an odd size: red on the left, and blue that is half
    /// transparent on the right. `float` says whether the device can draw into
    /// textures of 16-bit floats.
    pub fn draw_panel(&mut self, float: bool) -> wgpu::Texture {
        let html = "<!DOCTYPE html><html><head><style>body{margin:0}div{height:65px;background:linear-gradient(90deg,red 32px,#0000ff80 32px)}</style></head><body><div></div></body></html>";
        let document = self.draw_case(html, &HashMap::new(), &HashMap::new(), (65., 65.), 1.);
        let panel = panel_image(&self.device, UVec2::splat(65));
        let mut resolve = Resolve::new(&self.device, float);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        resolve.draw(
            &self.device,
            &mut encoder,
            &document.create_view(&Default::default()),
            &panel,
        );
        self.queue.submit([encoder.finish()]);
        (*panel.texture).clone()
    }

    /// Draws the deepest document that there can be.
    pub fn draw_depth(&mut self) -> wgpu::Texture {
        let html = "<!DOCTYPE html><html><head><style>body{margin:0}div{background:red;height:16px}\
                    </style></head><body></body></html>";
        let mut doc = document(html, &HashMap::new(), (16., 16.), 1.);
        let dom = doc.dom_mut();
        let mut parent = dom.body().unwrap();
        let mut boxes = Vec::new();
        for depth in dom.depth(parent) + 1..=MAX_DEPTH {
            let child = dom.create_element("div").unwrap();
            dom.append_child(parent, child).unwrap();
            boxes.push((child, depth));
            parent = child;
        }
        assert_eq!(dom.depth(parent), MAX_DEPTH);
        doc.update(&mut self.env());
        for (node, depth) in boxes {
            assert_eq!(doc.border_box(node).is_some(), depth <= MAX_BOX_DEPTH);
        }
        let mut encoded = self.encode(&doc);
        self.draw_encoded(&mut encoded)
    }

    /// Draws a bitmap glyph after the pages of the atlas had to grow.
    pub fn draw_atlas(&mut self) -> wgpu::Texture {
        // Fills the first two pages, so that the glyph opens a third one and
        // the texture has to grow.
        let pixels = vec![0; 1000 * 1000 * 4];
        for _ in 0..2 {
            self.glyphs.atlas_mut().insert(1000, 1000, &pixels).unwrap();
        }
        self.ui
            .upload_glyphs(&self.device, &self.queue, &mut self.glyphs);
        let mut resources = Fonts::default();
        let id = FontFile::named("hand.ttf", "Emoji");
        let hand = RegisteredFont::register(
            &mut resources,
            id,
            font_test_data::NOTO_HANDWRITING_SBIX.to_vec(),
        )
        .unwrap();
        assert_eq!(hand.family(), "Emoji");
        let html = "<!DOCTYPE html><html><head><style>body{margin:0;font:64px Emoji}\
                    </style></head><body>✍</body></html>";
        let mut doc = document(html, &HashMap::new(), (96., 96.), 1.);
        doc.update(&mut font_env(&mut resources, &mut Default::default()));
        let mut encoded = self.encode(&doc);
        assert!(self.glyphs.atlas_mut().page_count() >= 3);
        hand.unregister(&mut resources);
        assert!(resources.is_empty());
        self.draw_encoded(&mut encoded)
    }
}
