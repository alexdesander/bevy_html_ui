//! Panels: documents that are shown in the 3D world.
//!
//! The texture of a document holds premultiplied sRGB-encoded colors and has
//! no mip levels. A panel holds premultiplied linear colors, stored as sRGB,
//! and has all of them. [`Resolve`] converts one into the other with
//! `shaders/resolve.wgsl`.

use std::collections::HashMap;

use bevy_render::{renderer::RenderDevice, texture::GpuImage};
use glam::UVec2;
use wgpu::*;

const PANEL_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

/// The format of the copies of mip levels, if the device can draw into it. It
/// keeps the average of many pixels more exact.
const FLOAT_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

fn descriptor(size: UVec2) -> TextureDescriptor<'static> {
    TextureDescriptor {
        label: Some("UI panel"),
        size: Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        mip_level_count: size.max_element().ilog2() + 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: PANEL_FORMAT,
        usage: TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::TEXTURE_BINDING
            | TextureUsages::COPY_SRC,
        view_formats: &[],
    }
}

/// A new panel of `size` pixels.
pub(crate) fn panel_image(device: &RenderDevice, size: UVec2) -> GpuImage {
    let texture_descriptor = descriptor(size);
    let texture = device.create_texture(&texture_descriptor);
    GpuImage {
        texture_view: texture.create_view(&Default::default()),
        texture,
        texture_descriptor,
        texture_view_descriptor: None,
        sampler: device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        }),
        had_data: false,
    }
}

/// Converts documents to panels.
///
/// WebGL2 cannot read one mip level of a texture while it draws into another.
/// So each level is also drawn into a scratch texture, and the next level is
/// made from that copy.
pub(crate) struct Resolve {
    /// Makes the full size from the document.
    full_size: RenderPipeline,
    /// Makes the first smaller level, also from the document.
    first_mip: RenderPipeline,
    /// Makes each further level from the copy of the one before.
    next_mip: RenderPipeline,
    scratch_format: TextureFormat,
    /// The scratch textures, by size.
    scratch: HashMap<UVec2, Scratch>,
}

struct Scratch {
    view: TextureView,
    /// Whether it was used in this frame.
    used: bool,
}

impl Resolve {
    /// `float` says whether the device can draw into textures of 16-bit
    /// floats.
    pub(crate) fn new(device: &RenderDevice, float: bool) -> Self {
        let device = device.wgpu_device();
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("UI panel"),
            source: ShaderSource::Wgsl(include_str!("../shaders/resolve.wgsl").into()),
        });
        let scratch_format = if float { FLOAT_FORMAT } else { PANEL_FORMAT };
        let level = Some(ColorTargetState::from(PANEL_FORMAT));
        let copy = Some(ColorTargetState::from(scratch_format));
        let pipeline = |entry_point, targets: &[Option<ColorTargetState>]| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("UI panel"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(entry_point),
                    compilation_options: Default::default(),
                    targets,
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            full_size: pipeline("base", std::slice::from_ref(&level)),
            first_mip: pipeline("first", &[level.clone(), copy.clone()]),
            next_mip: pipeline("mip", &[level.clone(), copy.clone()]),
            scratch_format,
            scratch: HashMap::new(),
        }
    }

    /// Draws all mip levels of `panel` from the texture `document`, which has
    /// the same size.
    pub(crate) fn draw(
        &mut self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        document: &TextureView,
        panel: &GpuImage,
    ) {
        let device = device.wgpu_device();
        let mut source = document.clone();
        let mut size = panel.size_2d();
        for level in 0..panel.texture.mip_level_count() {
            let target = panel.texture.create_view(&TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let pipeline = match level {
                0 => &self.full_size,
                1 => &self.first_mip,
                _ => &self.next_mip,
            };
            if level == 0 {
                draw_level(device, encoder, pipeline, &source, &[attachment(&target)]);
                continue;
            }
            size = (size / 2).max(UVec2::ONE);
            let scratch = self
                .scratch
                .entry(size)
                .or_insert_with(|| Scratch::new(device, size, self.scratch_format));
            scratch.used = true;
            let targets = [attachment(&target), attachment(&scratch.view)];
            draw_level(device, encoder, pipeline, &source, &targets);
            source = scratch.view.clone();
        }
    }

    /// Ends a frame, and drops the scratch textures that it did not use.
    pub(crate) fn end_frame(&mut self) {
        self.scratch
            .retain(|_, scratch| std::mem::take(&mut scratch.used));
    }
}

impl Scratch {
    fn new(device: &Device, size: UVec2, format: TextureFormat) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            format,
            mip_level_count: 1,
            ..descriptor(size)
        });
        Self {
            view: texture.create_view(&Default::default()),
            used: false,
        }
    }
}

/// Fills `targets` with what `pipeline` makes of `source`.
fn draw_level(
    device: &Device,
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    source: &TextureView,
    targets: &[Option<RenderPassColorAttachment>],
) {
    let bind_group = device.create_bind_group(&BindGroupDescriptor {
        label: Some("UI panel"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[BindGroupEntry {
            binding: 0,
            resource: BindingResource::TextureView(source),
        }],
    });
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        color_attachments: targets,
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[]);
    pass.draw(0..3, 0..1);
}

fn attachment(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(Color::TRANSPARENT),
            store: StoreOp::Store,
        },
    })
}
