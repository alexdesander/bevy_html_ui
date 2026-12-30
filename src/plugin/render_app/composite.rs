//! Blending the screen documents over the output of the cameras.
//!
//! CSS blends sRGB-encoded colors. The GPU would blend the linear colors of the
//! output, so the shader does it instead. For this it must read the output,
//! which the texture of a window does not allow:
//!
//! 1. `prepare` puts a texture of our own in place of the output, before the
//!    cameras draw. The cameras then draw into this *scene*.
//! 2. After the cameras, [`Compositor::draw`] blends the documents over the
//!    scene and writes the result to the real output.
//!
//! One document is blended directly. Several documents are first blended into an
//! *overlay*, which is kept until one of them changes.

use super::UiRender;
use bevy_ecs::prelude::*;
use bevy_render::{
    camera::ExtractedCamera, render_resource::TextureView as View, renderer::RenderDevice,
    texture::OutputColorAttachment, view::ViewTargetAttachments,
};
use wgpu::*;

const SHADER: &str = r#"
@group(0) @binding(0) var overlay: texture_2d<f32>;
@group(0) @binding(1) var scene_texture: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0, 0.0, 1.0);
}

fn read_ui(at: vec2u) -> vec4f {
    if any(at >= textureDimensions(overlay)) { return vec4f(0.0); }
    return textureLoad(overlay, at, 0);
}

@fragment
fn layer(@builtin(position) p: vec4f) -> @location(0) vec4f {
    return read_ui(vec2u(p.xy));
}

@fragment
fn screen(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let at = vec2u(p.xy);
    let ui = read_ui(at);
    let scene = textureLoad(scene_texture, at, 0);
    let x = saturate(scene.rgb);
    let encoded = select(1.055 * pow(x, vec3f(1.0 / 2.4)) - 0.055, 12.92 * x, x <= vec3f(0.0031308));
    let color = ui + vec4f(encoded, scene.a) * (1.0 - ui.a);
    let y = saturate(color.rgb);
    let linear = select(pow((y + 0.055) / 1.055, vec3f(2.4)), y / 12.92, y <= vec3f(0.04045));
    return vec4f(linear, color.a);
}
"#;

pub(in crate::plugin) struct Compositor {
    /// The real output, while the scene is in its place.
    pub(super) output: Option<OutputColorAttachment>,
    /// What the cameras draw into.
    scene: Option<View>,
    overlay: Option<View>,
    /// The revisions of the documents in the overlay, from the bottom to the
    /// top. Empty if the overlay must be drawn again.
    pub(super) layers: Vec<u64>,
    /// Blends a document into the overlay.
    layer_pipeline: RenderPipeline,
    /// Blends the overlay over the scene. It depends on the format of the
    /// output.
    screen_pipeline: Option<RenderPipeline>,
    /// How often the overlay was drawn.
    #[cfg(test)]
    pub overlays: usize,
    /// How often the output was drawn.
    #[cfg(test)]
    pub composites: usize,
    /// Whether the scene was ever copied from another attachment.
    #[cfg(test)]
    pub copied: bool,
}

/// Lets go of the output of the last frame. A window's surface cannot give a new
/// texture while the last one is held.
pub(in crate::plugin) fn release(mut render: ResMut<UiRender>) {
    render.compositor.output = None;
}

/// Puts the scene in place of the output, if there are screen documents and a
/// camera that draws to it.
pub(in crate::plugin) fn prepare(
    mut render: ResMut<UiRender>,
    mut attachments: ResMut<ViewTargetAttachments>,
    cameras: Query<&ExtractedCamera>,
) {
    let render = &mut *render;
    let Some(target) = render.target.as_ref() else {
        return;
    };
    let is_drawn = cameras.iter().any(|camera| {
        camera.target.as_ref() == Some(target)
            && !matches!(camera.output_mode, bevy::camera::CameraOutputMode::Skip)
    });
    if render.visible.is_empty() || !is_drawn {
        return;
    }
    let Some(output) = attachments.get_mut(target) else {
        return;
    };
    let size = output.view.texture().size();
    let format = output.view_format;
    let scene = render
        .compositor
        .scene_for(&render.gpu.device, size, format)
        .clone();
    render.compositor.output = Some(std::mem::replace(
        output,
        OutputColorAttachment::new(scene, format),
    ));
}

impl Compositor {
    pub(super) fn new(device: &RenderDevice) -> Self {
        Self {
            output: None,
            scene: None,
            overlay: None,
            layers: Vec::new(),
            layer_pipeline: pipeline(
                device.wgpu_device(),
                TextureFormat::Rgba8Unorm,
                "layer",
                Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            screen_pipeline: None,
            #[cfg(test)]
            overlays: 0,
            #[cfg(test)]
            composites: 0,
            #[cfg(test)]
            copied: false,
        }
    }

    /// The scene for an output of this size and format, made again if they
    /// changed.
    fn scene_for(&mut self, device: &RenderDevice, size: Extent3d, format: TextureFormat) -> &View {
        if self
            .scene
            .as_ref()
            .is_none_or(|scene| scene.texture().format() != format)
        {
            // The shader blends with the scene itself.
            self.screen_pipeline = Some(pipeline(device.wgpu_device(), format, "screen", None));
            self.scene = None;
        }
        self.scene.take_if(|scene| scene.texture().size() != size);
        self.scene
            .get_or_insert_with(|| texture(device, size, format))
    }

    /// Blends `layers` over the scene and writes the result to `output`.
    ///
    /// `layers` are the revisions and textures of the documents, from the bottom
    /// to the top. `current` is the attachment that is in place of the output at
    /// this time.
    pub(super) fn draw<'a>(
        &mut self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        output: OutputColorAttachment,
        current: Option<&OutputColorAttachment>,
        mut layers: impl ExactSizeIterator<Item = (u64, &'a View)> + Clone,
    ) {
        let scene = self.scene.as_ref().unwrap();
        let size = scene.texture().size();
        // To take a screenshot, Bevy replaces the attachment after `prepare` ran.
        // The cameras then drew into that one, and it must get the result.
        let replaced = current.filter(|current| current.view.id() != scene.id());
        if let Some(current) = replaced {
            encoder.copy_texture_to_texture(
                current.view.texture().as_image_copy(),
                scene.texture().as_image_copy(),
                size,
            );
            #[cfg(test)]
            {
                self.copied = true;
            }
        }
        let destination = &replaced.unwrap_or(&output).view;

        let single = if layers.len() == 1 {
            self.layers.clear();
            layers.next().map(|(_, layer)| layer)
        } else {
            self.draw_overlay(device, encoder, size, layers);
            None
        };
        let documents = single.or(self.overlay.as_ref()).unwrap();
        let scene = self.scene.as_ref().unwrap();
        let pipeline = self.screen_pipeline.as_ref().unwrap();
        let mut pass = begin_pass(encoder, destination, pipeline);
        draw_textures(device, &mut pass, pipeline, "UI screen", [documents, scene]);
        #[cfg(test)]
        {
            self.composites += 1;
        }
    }

    /// Draws `layers` into the overlay, if one of them or the size changed.
    fn draw_overlay<'a>(
        &mut self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        size: Extent3d,
        layers: impl Iterator<Item = (u64, &'a View)> + Clone,
    ) {
        if self
            .overlay
            .as_ref()
            .is_none_or(|overlay| overlay.texture().size() != size)
        {
            self.overlay = Some(texture(device, size, TextureFormat::Rgba8Unorm));
            self.layers.clear();
        }
        let revisions = layers.clone().map(|(revision, _)| revision);
        if self.layers.iter().copied().eq(revisions) {
            return;
        }
        self.layers.clear();
        let overlay = self.overlay.as_ref().unwrap();
        let pipeline = &self.layer_pipeline;
        let mut pass = begin_pass(encoder, overlay, pipeline);
        for (revision, layer) in layers {
            self.layers.push(revision);
            draw_textures(device, &mut pass, pipeline, "UI layer", [layer]);
        }
        #[cfg(test)]
        {
            self.overlays += 1;
        }
    }
}

/// A pipeline that covers the whole target with the fragment shader
/// `entry_point`.
fn pipeline(
    device: &Device,
    format: TextureFormat,
    entry_point: &str,
    blend: Option<BlendState>,
) -> RenderPipeline {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("UI composite"),
        source: ShaderSource::Wgsl(SHADER.into()),
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("UI composite"),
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
            targets: &[Some(ColorTargetState {
                format,
                blend,
                write_mask: ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// A texture that can be drawn into, read by the shader and copied to.
fn texture(device: &RenderDevice, size: Extent3d, format: TextureFormat) -> View {
    device
        .create_texture(&TextureDescriptor {
            label: Some("UI composite"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_DST,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// Starts a pass that draws into the cleared `target` with `pipeline`.
fn begin_pass<'a>(
    encoder: &'a mut CommandEncoder,
    target: &View,
    pipeline: &RenderPipeline,
) -> RenderPass<'a> {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(Color::TRANSPARENT),
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass
}

/// Runs the shader over the whole target, with `textures` at the bindings from
/// 0 on.
fn draw_textures<const N: usize>(
    device: &RenderDevice,
    pass: &mut RenderPass,
    pipeline: &RenderPipeline,
    label: &str,
    textures: [&View; N],
) {
    let entries: [BindGroupEntry; N] = std::array::from_fn(|index| BindGroupEntry {
        binding: index as u32,
        resource: BindingResource::TextureView(textures[index]),
    });
    let group = device
        .wgpu_device()
        .create_bind_group(&BindGroupDescriptor {
            label: Some(label),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
}
