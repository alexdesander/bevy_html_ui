//! The uniform buffer of a draw call.

use bytemuck::NoUninit;
use wgpu::{util::DeviceExt, *};

use super::{ImageBinding, texture::DOCUMENT_FORMAT};
use crate::UiTextureEncoding;

/// The struct `Params` of `shaders/common.wgsl`, which describes the fields.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, NoUninit)]
pub(super) struct Params {
    pub(super) viewport: [f32; 2],
    pub(super) origin: [f32; 2],
    pub(super) extent: [f32; 2],
    pub(super) levels: u32,
    pub(super) encoding: u32,
    pub(super) image_size: [f32; 2],
    pub(super) capacity: u32,
    pub(super) glyph_limit: u32,
}

const _: () = {
    use std::mem::offset_of;
    assert!(size_of::<Params>() == 48);
    assert!(offset_of!(Params, levels) == 24);
    assert!(offset_of!(Params, encoding) == 28);
    assert!(offset_of!(Params, image_size) == 32);
    assert!(offset_of!(Params, capacity) == 40);
    assert!(offset_of!(Params, glyph_limit) == 44);
};

impl Params {
    /// Describes the image that a draw call shows.
    pub(super) fn set_image(&mut self, image: &ImageBinding) {
        self.levels = image.mips;
        self.image_size = image.size.as_vec2().to_array();
        let linear = image.encoding == UiTextureEncoding::Linear;
        // A texture that holds what the document texture holds can use the
        // sampler. The shader has to convert the pixels of any other before it
        // blends them.
        let converts =
            linear || !image.premultiplied || image.view.texture().format() != DOCUMENT_FORMAT;
        if converts {
            self.encoding = UiTextureEncoding::GAME
                | (u32::from(linear) * UiTextureEncoding::LINEAR)
                | (u32::from(!image.premultiplied) * UiTextureEncoding::STRAIGHT);
        }
    }
}

/// The uniform buffers of a document.
///
/// A document that is drawn again mostly needs the same ones in the same
/// order, so they are kept from one time to the next.
#[derive(Default)]
pub(super) struct Uniforms {
    kept: Vec<Uniform>,
    /// How many of `kept` were used since `start`.
    used: usize,
}

struct Uniform {
    params: Params,
    buffer: Buffer,
}

impl Uniforms {
    /// Starts to draw the document.
    pub(super) fn start(&mut self) {
        self.used = 0;
    }

    /// A buffer that holds `params`, for the next draw call.
    pub(super) fn buffer(&mut self, device: &Device, params: Params) -> &Buffer {
        // Most draw calls have the parameters of the one before.
        if self.used == 0 || self.kept[self.used - 1].params != params {
            if self
                .kept
                .get(self.used)
                .is_none_or(|uniform| uniform.params != params)
            {
                self.replace(device, params);
            }
            self.used += 1;
        }
        &self.kept[self.used - 1].buffer
    }

    /// Puts a new buffer at the index `used`.
    fn replace(&mut self, device: &Device, params: Params) {
        let buffer = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("UI parameters"),
            contents: bytemuck::bytes_of(&params),
            usage: BufferUsages::UNIFORM,
        });
        let uniform = Uniform { params, buffer };
        if self.used == self.kept.len() {
            self.kept.push(uniform);
        } else {
            self.kept[self.used] = uniform;
        }
    }

    /// Ends drawing, and drops the buffers that were not used.
    pub(super) fn finish(&mut self) {
        self.kept.truncate(self.used);
    }
}
