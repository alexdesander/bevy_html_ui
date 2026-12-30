//! The two pipelines that draw documents, and the samplers of their images.
//!
//! Both draw every instance as a rectangle of two triangles. The bindings are
//! the same as in the shaders:
//!
//! | Binding | For quads | For glyphs |
//! | --- | --- | --- |
//! | 0 | [`Params`](super::params::Params) | the same |
//! | 1 | the table of words | the same |
//! | 2 | the table of clips | the table of glyph words |
//! | 3 | the table of transforms | the table of text blocks |
//! | 4 | the image | the pages of bitmap glyphs |
//! | 5 | its sampler | the sampler of the pages |
//! | 6 | the texture with the pictures of groups | |

use bevy_render::renderer::RenderDevice;
use wgpu::*;

use super::texture::DOCUMENT_FORMAT;
use crate::render::{
    encode::{QuadInstance, Sampling},
    text::GlyphInstance,
};

/// A render pipeline and the layout of its only bind group.
pub(super) struct Pipeline {
    pub(super) pipeline: RenderPipeline,
    pub(super) layout: BindGroupLayout,
}

impl Pipeline {
    /// The pipeline that draws [`QuadInstance`]s.
    pub(super) fn quads(device: &RenderDevice) -> Self {
        Self::new::<QuadInstance>(
            device,
            concat!(
                include_str!("../shaders/common.wgsl"),
                include_str!("../shaders/ui.wgsl")
            ),
            &vertex_attr_array![
                0 => Float32x4,
                1 => Float32x4,
                2 => Float32x4,
                3 => Float32x4,
                4 => Uint32x4,
            ],
        )
    }

    /// The pipeline that draws [`GlyphInstance`]s.
    pub(super) fn glyphs(device: &RenderDevice) -> Self {
        Self::new::<GlyphInstance>(
            device,
            concat!(
                include_str!("../shaders/common.wgsl"),
                include_str!("../shaders/slug.wgsl"),
                include_str!("../shaders/text.wgsl")
            ),
            &vertex_attr_array![
                0 => Float32x4,
                1 => Float32x4,
                2 => Float32x2,
                3 => Uint32x2,
                4 => Uint32x4,
            ],
        )
    }

    /// The pipeline for instances of the type `T`, whose fields are
    /// `attributes`.
    fn new<T>(device: &RenderDevice, source: &str, attributes: &[VertexAttribute]) -> Self {
        let device = device.wgpu_device();
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("UI"),
            source: ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("UI"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: size_of::<T>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes,
                })],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: DOCUMENT_FORMAT,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            layout: pipeline.get_bind_group_layout(0),
            pipeline,
        }
    }
}

/// One sampler for each [`Sampling`].
pub(super) struct Samplers {
    /// Those that blend pixels. Bit 0 of the index is whether the image
    /// repeats along x, and bit 1 whether it repeats along y.
    smooth: [Sampler; 4],
    pixelated: Sampler,
}

impl Samplers {
    pub(super) fn new(device: &RenderDevice) -> Self {
        let device = device.wgpu_device();
        let smooth = std::array::from_fn(|index| {
            let mode = |bit: usize| {
                if index & bit != 0 {
                    AddressMode::Repeat
                } else {
                    AddressMode::ClampToEdge
                }
            };
            device.create_sampler(&SamplerDescriptor {
                address_mode_u: mode(1),
                address_mode_v: mode(2),
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            })
        });
        Self {
            smooth,
            pixelated: device.create_sampler(&Default::default()),
        }
    }

    pub(super) fn of(&self, sampling: Sampling) -> &Sampler {
        match sampling {
            Sampling::Pixelated => &self.pixelated,
            Sampling::Smooth { repeat_x, repeat_y } => {
                &self.smooth[usize::from(repeat_x) + 2 * usize::from(repeat_y)]
            }
        }
    }

    /// The sampler for the pages of bitmap glyphs, and for draw calls without
    /// an image.
    pub(super) fn clamped(&self) -> &Sampler {
        &self.smooth[0]
    }
}
