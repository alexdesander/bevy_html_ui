//! What a document has on the GPU, and uploading to it.

use bevy_render::{
    render_resource::TextureView,
    renderer::{RenderDevice, RenderQueue},
};
use glam::UVec2;

use super::{
    instances::Instances,
    params::Uniforms,
    surfaces::Surface,
    table::{Table, table_capacity},
};
use crate::render::encode::{
    Encoded,
    groups::{GroupPass, Segment},
};

/// The arrays of a document and the texture it is drawn into.
pub(crate) struct DocumentGpu {
    /// The texture of the document. It can be smaller than `viewport`, because
    /// of the limits of the device.
    pub(super) surface: Surface,
    /// The size of the document in pixels.
    pub(super) viewport: UVec2,
    pub(super) arrays: Arrays,
    /// How to draw it. Empty if there is nothing to draw, or no upload yet.
    pub(super) passes: Vec<GroupPass>,
    pub(super) uniforms: Uniforms,
    /// Whether the warning that the document is too large was given.
    warned: bool,
    /// How many bytes the last upload wrote.
    #[cfg(test)]
    pub(super) bytes: usize,
}

/// The arrays of an [`Encoded`] on the GPU.
pub(super) struct Arrays {
    pub(super) quads: Instances,
    pub(super) glyphs: Instances,
    pub(super) clips: Table,
    pub(super) transforms: Table,
    pub(super) blocks: Table,
    pub(super) data: Table,
}

impl DocumentGpu {
    /// A document of `size` pixels, which needs an upload before it is drawn.
    pub(crate) fn new(device: &RenderDevice, size: UVec2) -> Self {
        Self {
            surface: Surface::new(device, size),
            viewport: size,
            arrays: Arrays {
                quads: Instances::default(),
                glyphs: Instances::default(),
                clips: Table::new(device),
                transforms: Table::new(device),
                blocks: Table::new(device),
                data: Table::new(device),
            },
            passes: Vec::new(),
            uniforms: Uniforms::default(),
            warned: false,
            #[cfg(test)]
            bytes: 0,
        }
    }

    /// The texture that [`draw`](Self::draw) draws into. It holds
    /// premultiplied sRGB-encoded colors.
    pub(crate) fn view(&self) -> &TextureView {
        &self.surface.view
    }

    /// Writes what changed in `encoded` since the last upload, and clears its
    /// changes. If `encoded` has another size than this document, nothing is
    /// written, and nothing is drawn until the next upload.
    pub(crate) fn upload(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoded: &mut Encoded,
    ) {
        #[cfg(test)]
        {
            self.bytes = 0;
        }
        if encoded.size.0 == 0 || encoded.size.1 == 0 || self.viewport != UVec2::from(encoded.size)
        {
            self.passes.clear();
            return;
        }
        // The arrays do not hold an earlier version.
        if self.passes.is_empty() {
            encoded.mark_all();
        }
        if !self.warned {
            self.warned = self.warn_if_too_large(device, encoded);
        }
        let _bytes = self.arrays.upload(device, queue, encoded);
        #[cfg(test)]
        {
            self.bytes = _bytes;
        }
        encoded.clear_changes();
        if encoded.passes.is_empty() {
            self.passes = vec![whole_document(encoded)];
        } else {
            self.passes.clone_from(&encoded.passes);
        }
    }

    /// Warns if the device cannot hold all of the document. Returns whether it
    /// did.
    fn warn_if_too_large(&self, device: &RenderDevice, encoded: &Encoded) -> bool {
        let limits = device.limits();
        let table_words = [
            size_of_val(encoded.data.as_slice()),
            size_of_val(encoded.clips.as_slice()),
            size_of_val(encoded.transforms.as_slice()),
            size_of_val(encoded.blocks.as_slice()),
        ]
        .map(|bytes| bytes / size_of::<u32>());
        let too_large_for_textures = table_words
            .into_iter()
            .any(|words| words > table_capacity(device))
            || self.viewport.cmpgt(self.surface.size).any()
            || encoded
                .surfaces
                .iter()
                .any(|&(width, height)| width.max(height) > limits.max_texture_dimension_2d);
        if too_large_for_textures {
            tracing::warn!("UI document exceeds device texture limits, omitting excess data");
            return true;
        }
        let too_many_instances = [
            size_of_val(encoded.quads.as_slice()),
            size_of_val(encoded.glyphs.as_slice()),
        ]
        .into_iter()
        .any(|bytes| bytes as u64 > limits.max_buffer_size);
        if too_many_instances {
            tracing::warn!("UI instances exceed max_buffer_size, omitting excess instances");
        }
        too_many_instances
    }
}

impl Arrays {
    /// Writes what changed. Returns how many bytes that were.
    fn upload(&mut self, device: &RenderDevice, queue: &RenderQueue, encoded: &Encoded) -> usize {
        let changes = encoded.changes();
        let instances = self
            .quads
            .upload(device, queue, &encoded.quads, &changes.quads.0)
            + self
                .glyphs
                .upload(device, queue, &encoded.glyphs, &changes.glyphs.0);
        let tables = self
            .clips
            .upload(device, queue, &encoded.clips, &changes.clips.0)
            + self
                .transforms
                .upload(device, queue, &encoded.transforms, &changes.transforms.0)
            + self
                .blocks
                .upload(device, queue, &encoded.blocks, &changes.blocks.0)
            + self
                .data
                .upload(device, queue, &encoded.data, &changes.data.0);
        instances + tables
    }
}

/// The only pass of a document in which no group is a picture.
fn whole_document(encoded: &Encoded) -> GroupPass {
    let (width, height) = encoded.size;
    GroupPass {
        depth: 0,
        clear: true,
        segments: vec![Segment {
            area: [0, 0, width, height],
            origin: [0.0; 2],
            batches: encoded.batches.clone(),
        }],
    }
}
