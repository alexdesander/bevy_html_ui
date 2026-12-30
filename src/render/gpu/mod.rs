//! Uploads encoded documents and draws them, with wgpu.
//!
//! [`UiGpu`] holds what all documents share: the pipelines and the glyphs.
//! Each document has a [`DocumentGpu`] with its arrays and the texture it is
//! drawn into. One frame goes like this:
//!
//! 1. [`UiGpu::upload_glyphs`] writes the glyphs that are new in the cache.
//! 2. [`DocumentGpu::upload`] writes what changed in the arrays of a document.
//! 3. [`GroupSurfaces::reserve`] makes the textures for groups large enough.
//! 4. [`DocumentGpu::draw`] draws the document.
//! 5. [`Resolve`](panel_image::Resolve) turns the texture of a document into
//!    a panel, if it is shown in the 3D world.
//!
//! # Limits
//!
//! Everything has to work with WebGL2. It has no storage buffers, so tables
//! are textures. A document can also be too large for a device. What does not
//! fit is left out, with one warning.
//!
//! # Files
//!
//! | File | What it holds |
//! | --- | --- |
//! | `pipeline` | the pipelines for quads and for glyphs, and the samplers |
//! | `document` | [`DocumentGpu`], and uploading to it |
//! | `draw` | drawing a document |
//! | `params` | the uniform buffers of the draw calls |
//! | `surfaces` | the textures that documents and groups are drawn into |
//! | `instances`, `table`, `pages`, `image` | the data on the GPU: vertex buffers, tables, bitmap glyphs, images |
//! | `texture` | creating textures and writing to them |
//! | `panel_image` | panels and their mip levels |

mod document;
mod draw;
mod image;
mod instances;
mod pages;
pub(crate) mod panel_image;
mod params;
mod pipeline;
mod surfaces;
mod table;
mod texture;

#[cfg(test)]
pub(crate) mod tests;

pub(crate) use document::DocumentGpu;
pub(crate) use image::{ImageBinding, upload_image};
pub(crate) use surfaces::GroupSurfaces;

use bevy_render::{
    render_resource::TextureView,
    renderer::{RenderDevice, RenderQueue},
};
use glam::UVec2;

use crate::render::text::GlyphCache;
use pages::Pages;
use pipeline::{Pipeline, Samplers};
use surfaces::Surface;
use table::{Table, table_capacity};

/// What all documents share on the GPU.
pub(crate) struct UiGpu {
    pub(crate) device: RenderDevice,
    quads: Pipeline,
    glyphs: Pipeline,
    samplers: Samplers,
    /// A texture of one pixel, for bindings that a draw call does not use.
    empty: TextureView,
    /// The outlines and paints of glyphs, as words.
    glyph_words: Table,
    /// How many words `glyph_words` holds.
    uploaded_words: usize,
    /// The bitmaps of glyphs.
    pages: Pages,
    /// Whether some glyphs did not fit. The shader then leaves them out.
    glyphs_cut: bool,
}

impl UiGpu {
    pub(crate) fn new(device: &RenderDevice) -> Self {
        Self {
            device: device.clone(),
            quads: Pipeline::quads(device),
            glyphs: Pipeline::glyphs(device),
            samplers: Samplers::new(device),
            empty: Surface::new(device, UVec2::ONE).view,
            glyph_words: Table::new(device),
            uploaded_words: 0,
            pages: Pages::new(device, 2),
            glyphs_cut: false,
        }
    }

    /// Writes the glyphs that are new in `glyphs` since the last call.
    pub(crate) fn upload_glyphs(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        glyphs: &mut GlyphCache,
    ) {
        let words = glyphs.data().fitting_words(table_capacity(device));
        if !self.glyphs_cut && words.len() < glyphs.data().words().len() {
            self.glyphs_cut = true;
            tracing::warn!("UI glyph texture is full, omitting excess glyphs");
        }
        // The cache only ever adds words.
        if self.uploaded_words != words.len() {
            let new = self.uploaded_words..words.len();
            self.glyph_words
                .upload(device, queue, words, std::slice::from_ref(&new));
            self.uploaded_words = words.len();
        }
        self.pages.upload(device, queue, glyphs.atlas_mut());
    }
}
