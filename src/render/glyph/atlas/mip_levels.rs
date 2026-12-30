//! The mip levels of an image in the atlas.

use super::{ATLAS_MIP_LEVELS, align};
use crate::render::glyph::color_math::{linear_to_srgb, srgb_to_linear};

/// The levels of the cell of an image, as RGBA like the image, each half the
/// size of the one before it.
///
/// Level 0 is the image, padded with transparent texels to the size of its
/// cell. The others are averaged in linear light.
pub(in crate::render::glyph) fn mip_levels(width: u32, height: u32, rgba: &[u8]) -> Vec<Vec<u8>> {
    let (cell_width, cell_height) = (align(width) as usize, align(height) as usize);
    let row_bytes = width as usize * 4;
    let mut full = vec![0; cell_width * cell_height * 4];
    for (row, texels) in rgba.chunks_exact(row_bytes).enumerate() {
        full[row * cell_width * 4..][..row_bytes].copy_from_slice(texels);
    }

    let mut linear = Linear::decode(cell_width, cell_height, &full);
    let mut levels = Vec::with_capacity(ATLAS_MIP_LEVELS as usize);
    levels.push(full);
    while levels.len() < ATLAS_MIP_LEVELS as usize {
        linear = linear.halved();
        levels.push(linear.encode());
    }
    levels
}

/// An image of premultiplied linear RGBA.
struct Linear {
    width: usize,
    height: usize,
    texels: Vec<[f32; 4]>,
}

impl Linear {
    fn decode(width: usize, height: usize, rgba: &[u8]) -> Self {
        let mut texels = vec![[0.0f32; 4]; width * height];
        for (texel, encoded) in texels.iter_mut().zip(rgba.as_chunks::<4>().0) {
            // Most texels are transparent, and stay zero.
            if *encoded != [0; 4] {
                let [red, green, blue, alpha] = *encoded;
                *texel = [
                    srgb_to_linear(red),
                    srgb_to_linear(green),
                    srgb_to_linear(blue),
                    f32::from(alpha) / 255.0,
                ];
            }
        }
        Self {
            width,
            height,
            texels,
        }
    }

    /// The image at half the size, each texel the average of a 2 × 2 block.
    fn halved(&self) -> Self {
        let (width, height) = (self.width / 2, self.height / 2);
        let average = |index: usize| {
            let (row, column) = (index / width * 2, index % width * 2);
            let mut sum = [0.0; 4];
            for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let texel = self.texels[(row + dy) * self.width + column + dx];
                for channel in 0..4 {
                    sum[channel] += texel[channel];
                }
            }
            sum.map(|channel| channel / 4.0)
        };
        Self {
            width,
            height,
            texels: (0..width * height).map(average).collect(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(self.texels.len() * 4);
        for texel in &self.texels {
            // Most texels are transparent, and zero encodes to zero.
            rgba.extend(if *texel == [0.0; 4] {
                [0; 4]
            } else {
                [
                    linear_to_srgb(texel[0]),
                    linear_to_srgb(texel[1]),
                    linear_to_srgb(texel[2]),
                    (texel[3].clamp(0.0, 1.0) * 255.0).round() as u8,
                ]
            });
        }
        rgba
    }
}
