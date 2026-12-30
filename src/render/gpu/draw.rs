//! Draws a document with one draw call for each batch.

use std::ops::Range;

use wgpu::*;

use super::{
    DocumentGpu, GroupSurfaces, ImageBinding, UiGpu,
    document::Arrays,
    params::{Params, Uniforms},
    pipeline::Pipeline,
    surfaces::Surface,
    table::table_capacity,
};
use crate::{
    ImageId,
    render::{
        encode::{Batch, QuadInstance, Sampling, groups::Segment},
        text::GlyphInstance,
    },
};

impl DocumentGpu {
    /// Draws what was uploaded last into the texture of the document.
    ///
    /// `groups` has to be large enough for the document. `images` gives the
    /// texture of an image. The quads of an image without one are left out.
    pub(crate) fn draw(
        &mut self,
        encoder: &mut CommandEncoder,
        ui: &UiGpu,
        groups: &GroupSurfaces,
        images: &dyn Fn(ImageId) -> Option<ImageBinding>,
    ) {
        let base_params = Params {
            viewport: self.viewport.as_vec2().to_array(),
            origin: [0.0; 2],
            extent: [0.0; 2],
            levels: 0,
            encoding: 0,
            image_size: [0.0; 2],
            capacity: table_capacity(&ui.device) as u32,
            glyph_limit: if ui.glyphs_cut {
                ui.uploaded_words as u32
            } else {
                u32::MAX
            },
        };
        self.uniforms.start();
        for group_pass in &self.passes {
            let target = match group_pass.depth {
                0 => Some(&self.surface),
                depth => groups.get(depth),
            };
            let Some(target) = target else {
                continue;
            };
            let children = groups.get(group_pass.depth + 1);
            let mut painter = Painter {
                ui,
                arrays: &self.arrays,
                images,
                target,
                children: children.map_or(&ui.empty, |surface| &surface.view),
                uniforms: &mut self.uniforms,
                pass: begin_pass(encoder, target, group_pass.clear),
                params: Params {
                    extent: target.size.as_vec2().to_array(),
                    ..base_params
                },
            };
            for segment in &group_pass.segments {
                painter.segment(segment);
            }
        }
        self.uniforms.finish();
    }
}

fn begin_pass<'a>(
    encoder: &'a mut CommandEncoder,
    target: &Surface,
    clear: bool,
) -> RenderPass<'a> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            view: &target.view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: if clear {
                    LoadOp::Clear(Color::TRANSPARENT)
                } else {
                    LoadOp::Load
                },
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

/// Records the draw calls of one pass.
struct Painter<'a> {
    ui: &'a UiGpu,
    arrays: &'a Arrays,
    images: &'a dyn Fn(ImageId) -> Option<ImageBinding>,
    target: &'a Surface,
    /// The texture with the pictures of the groups that the pass shows.
    children: &'a TextureView,
    uniforms: &'a mut Uniforms,
    pass: RenderPass<'a>,
    /// The parameters of the current segment, without an image.
    params: Params,
}

impl Painter<'_> {
    fn segment(&mut self, segment: &Segment) {
        let [x, y, width, height] = segment.area;
        let size = self.target.size;
        // The texture can be smaller than planned, because of the limits of
        // the device.
        if x >= size.x || y >= size.y || width == 0 || height == 0 {
            return;
        }
        self.pass
            .set_scissor_rect(x, y, width.min(size.x - x), height.min(size.y - y));
        self.params.origin = segment.origin;
        for batch in &segment.batches {
            match batch {
                Batch::Quads { range, image } => self.quads(range, *image),
                Batch::Glyphs(range) => self.glyphs(range),
            }
        }
    }

    fn quads(&mut self, range: &Range<u32>, image: Option<(ImageId, Sampling)>) {
        let (ui, arrays) = (self.ui, self.arrays);
        let mut params = self.params;
        let mut sampler = ui.samplers.clamped();
        let mut shown = None;
        if let Some((id, sampling)) = image {
            let Some(image) = (self.images)(id) else {
                return;
            };
            params.set_image(&image);
            sampler = ui.samplers.of(sampling);
            shown = Some(image);
        }
        let image = shown.as_ref().map_or(&ui.empty, |image| &image.view);
        let device = ui.device.wgpu_device();
        let resources = [
            self.uniforms.buffer(device, params).as_entire_binding(),
            BindingResource::TextureView(&arrays.data.view),
            BindingResource::TextureView(&arrays.clips.view),
            BindingResource::TextureView(&arrays.transforms.view),
            BindingResource::TextureView(image),
            BindingResource::Sampler(sampler),
            BindingResource::TextureView(self.children),
        ];
        set_pipeline(&mut self.pass, device, &ui.quads, resources);
        arrays.quads.draw::<QuadInstance>(&mut self.pass, range);
    }

    fn glyphs(&mut self, range: &Range<u32>) {
        let (ui, arrays) = (self.ui, self.arrays);
        let device = ui.device.wgpu_device();
        let resources = [
            self.uniforms
                .buffer(device, self.params)
                .as_entire_binding(),
            BindingResource::TextureView(&arrays.data.view),
            BindingResource::TextureView(&ui.glyph_words.view),
            BindingResource::TextureView(&arrays.blocks.view),
            BindingResource::TextureView(&ui.pages.view),
            BindingResource::Sampler(ui.samplers.clamped()),
        ];
        set_pipeline(&mut self.pass, device, &ui.glyphs, resources);
        arrays.glyphs.draw::<GlyphInstance>(&mut self.pass, range);
    }
}

/// Selects `pipeline` with `resources` as its bindings 0, 1 and so on.
fn set_pipeline<const COUNT: usize>(
    pass: &mut RenderPass,
    device: &Device,
    pipeline: &Pipeline,
    resources: [BindingResource; COUNT],
) {
    let mut bindings = 0..;
    let entries = resources.map(|resource| BindGroupEntry {
        binding: bindings.next().unwrap_or_default(),
        resource,
    });
    let bind_group = device.create_bind_group(&BindGroupDescriptor {
        label: Some("UI"),
        layout: &pipeline.layout,
        entries: &entries,
    });
    pass.set_pipeline(&pipeline.pipeline);
    pass.set_bind_group(0, &bind_group, &[]);
}
