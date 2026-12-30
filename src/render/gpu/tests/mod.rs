//! Tests that draw documents and check the pixels.
//!
//! They need a GPU with a Vulkan driver, and skip themselves without one.
//! [`Drawing`] draws a document into an [`Image`]. The pictures that Chromium
//! drew are compared in `pictures`.

mod borders;
mod boxes;
mod clips;
mod documents;
mod game_textures;
mod gradients;
mod groups;
mod images;
mod limits;
mod performance;
mod picture_comparison;
mod pictures;
mod shapes;
mod text;
mod transforms;
mod updates;

use bevy_render::renderer::RenderQueue;
use wgpu::{TextureFormat, util::DeviceExt};

use shapes::{assert_shape, border_words, in_rounded, sampled};

use super::{DocumentGpu, ImageBinding, upload_image};
use crate::{
    Document, ImageState, Rect,
    UiTextureEncoding::{self, Linear, Srgb},
    paint::Item,
    render::{
        encode::{Batch, ClipRecord, Encoded, QuadInstance, tests::painted_in},
        image::UiImage,
        testing::{Renderer, readback},
    },
    test_support::log::warnings,
};

/// A [`Renderer`] on a device with the limits of WebGL2.
pub(crate) struct Drawing(Renderer);

impl std::ops::Deref for Drawing {
    type Target = Renderer;
    fn deref(&self) -> &Renderer {
        &self.0
    }
}

impl std::ops::DerefMut for Drawing {
    fn deref_mut(&mut self) -> &mut Renderer {
        &mut self.0
    }
}

impl Drawing {
    pub(crate) fn new() -> Option<Self> {
        Self::with_limit(None)
    }

    fn with_limit(limit: Option<u32>) -> Option<Self> {
        Self::with_device(
            |limits| {
                if let Some(limit) = limit {
                    limits.max_texture_dimension_2d = limit;
                }
            },
            wgpu::Features::empty(),
        )
    }

    fn with_device(
        configure: impl FnOnce(&mut wgpu::Limits),
        required_features: wgpu::Features,
    ) -> Option<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
            Ok(adapter) => adapter,
            Err(error) => {
                eprintln!("skipping GPU test, no adapter: {error}");
                return None;
            }
        };
        let mut limits =
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        configure(&mut limits);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: limits,
            required_features,
            ..Default::default()
        }))
        .unwrap();
        Some(Self(Renderer::new(device.into(), RenderQueue::new(queue))))
    }

    pub(crate) fn draw(&mut self, encoded: &Encoded) -> Image {
        let texture = self.draw_encoded(&mut encoded.clone());
        self.read(&texture)
    }

    fn read(&self, texture: &wgpu::Texture) -> Image {
        let (buffer, stride) = readback(&self.device, &self.queue, texture);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |result| result.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let data = buffer.slice(..).get_mapped_range().unwrap();
        let (width, height) = (texture.width(), texture.height());
        let texels = data
            .chunks_exact(stride)
            .flat_map(|row| &row[..width as usize * 4])
            .copied()
            .collect();
        Image {
            width,
            height,
            texels,
        }
    }

    pub(crate) fn finish(self) {
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn draw_at(&mut self, css: &str, body: &str, size: (f32, f32), scale: f32) -> Image {
        let css = format!("body {{ margin: 0; font: 10px Ahem }} {css}");
        let document = painted_in(&css, body, size, scale);
        let encoded = self.encode(&document);
        self.draw(&encoded)
    }

    /// Draws a document of 64 by 48 CSS px at scale 1.
    fn draw_body(&mut self, css: &str, body: &str) -> Image {
        self.draw_at(css, body, (64.0, 48.0), 1.0)
    }

    /// A white fill of `rect` with square corners and no clip. It is for quads
    /// that no display list would have. Only the encoder makes quads, so this
    /// takes one from an encoded document and moves it.
    fn white_quad(&mut self, rect: [f32; 4]) -> QuadInstance {
        let document = painted_in(
            "div { width: 1px; height: 1px; background: white }",
            "<div></div>",
            (8.0, 8.0),
            1.0,
        );
        let mut quad = self.encode(&document).quads[0];
        quad.rect = rect;
        quad
    }

    /// Draws `quads` as one batch into a new texture of `size`.
    fn draw_quads(&mut self, size: (u32, u32), quads: Vec<QuadInstance>) -> Image {
        self.draw_quads_with(size, quads, Vec::new(), Vec::new())
    }

    /// Like [`draw_quads`](Self::draw_quads), with the clips and the data words
    /// that the quads refer to.
    fn draw_quads_with(
        &mut self,
        size: (u32, u32),
        quads: Vec<QuadInstance>,
        clips: Vec<[f32; 4]>,
        data: Vec<u32>,
    ) -> Image {
        let encoded = Encoded {
            batches: vec![Batch::Quads {
                range: 0..quads.len() as u32,
                image: None,
            }],
            quads,
            clips: clips
                .into_iter()
                .map(|rect| ClipRecord::new(rect, 0))
                .collect(),
            data,
            size,
            ..Encoded::default()
        };
        self.draw(&encoded)
    }

    /// Makes a texture in the way that a game does. `texels` has all mip
    /// levels, one after the other.
    fn game_texture(
        &self,
        format: TextureFormat,
        (width, height): (u32, u32),
        mips: u32,
        texels: &[u8],
        encoding: UiTextureEncoding,
        premultiplied: bool,
    ) -> ImageBinding {
        let desc = wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        let texture = self.device.wgpu_device().create_texture_with_data(
            &self.queue,
            &desc,
            Default::default(),
            texels,
        );
        ImageBinding {
            view: texture.create_view(&Default::default()).into(),
            encoding,
            premultiplied,
            size: (width, height).into(),
            mips,
        }
    }

    /// Draws a document in which every image is `image`.
    fn draw_showing(
        &mut self,
        image: &ImageBinding,
        css: &str,
        body: &str,
        size: (f32, f32),
    ) -> Image {
        let css = format!("body {{ margin: 0; font: 10px Ahem }} {css}");
        let mut document = painted_in(&css, body, size, 1.0);
        for used in document.images().cloned().collect::<Vec<_>>() {
            self.images.insert(used.source.url.clone(), image.clone());
            document.set_image(used.id, loaded(image.size.x, image.size.y));
        }
        crate::test_support::LayOut::paint(&mut document);
        let encoded = self.encode(&document);
        self.draw(&encoded)
    }
}

/// The pixels of a document texture as RGBA bytes, row by row.
#[derive(PartialEq, Debug)]
pub(crate) struct Image {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) texels: Vec<u8>,
}

impl Image {
    pub(crate) fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * self.width + x) * 4) as usize;
        self.texels[start..start + 4].try_into().unwrap()
    }

    /// Fails unless every pixel has the color `expected(x, y)`.
    #[track_caller]
    pub(crate) fn assert_all(&self, expected: impl Fn(u32, u32) -> [u8; 4]) {
        let wrong = self.wrong(expected);
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    /// The place and the color of every pixel that is not `expected(x, y)`.
    pub(crate) fn wrong(&self, expected: impl Fn(u32, u32) -> [u8; 4]) -> Vec<(u32, u32, [u8; 4])> {
        let mut wrong = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if self.at(x, y) != expected(x, y) {
                    wrong.push((x, y, self.at(x, y)));
                }
            }
        }
        wrong
    }
}

const CLEAR: [u8; 4] = [0; 4];

const RED: [u8; 4] = [255, 0, 0, 255];

const GREEN: [u8; 4] = [0, 255, 0, 255];

const WHITE: [u8; 4] = [255; 4];

pub(crate) fn inside(x: u32, y: u32, [left, top, right, bottom]: [u32; 4]) -> bool {
    (left..right).contains(&x) && (top..bottom).contains(&y)
}

/// Whether two colors differ by at most `by` in each channel.
fn near(a: [u8; 4], b: [u8; 4], by: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= by)
}

fn png_file(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    png_of(width, height, &color.repeat((width * height) as usize))
}

fn png_of(width: u32, height: u32, texels: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(texels).unwrap();
    writer.finish().unwrap();
    file
}

fn loaded(width: u32, height: u32) -> ImageState {
    ImageState::Loaded { width, height }
}
