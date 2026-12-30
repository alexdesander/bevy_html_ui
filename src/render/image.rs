//! The images of `<img>` and `background-image` as the renderer draws them.

use bevy::asset::Asset;
use bevy_reflect::TypePath;
use glam::{UVec2, Vec4};

use super::png;
use crate::revision::next_revision;

/// A decoded image with all its mip levels, ready to be uploaded.
#[derive(Asset, TypePath)]
pub(crate) struct UiImage {
    /// A number that no other image has.
    pub(crate) version: u64,
    /// The size of the full image in pixels.
    pub(crate) size: UVec2,
    /// The full image, then each level half the size of the one before it,
    /// down to one texel.
    ///
    /// Texels are sRGB-encoded RGBA with premultiplied alpha.
    pub(crate) levels: Vec<Vec<u8>>,
}

impl UiImage {
    /// Decodes a PNG and builds its mip levels.
    ///
    /// # Errors
    /// If the file is no valid PNG, or if the image is wider or higher than
    /// `limit`.
    pub(crate) fn decode(bytes: &[u8], limit: u32) -> Result<Self, String> {
        let image = png::decode_png(bytes, limit)?;
        let size = UVec2::new(image.width, image.height);
        let mut level = image.rgba;
        premultiply(&mut level);
        let mut levels = vec![level];
        let mut level_size = size;
        while level_size.max_element() > 1 {
            let next_size = (level_size / 2).max(UVec2::ONE);
            levels.push(scale(levels.last().unwrap(), level_size, next_size));
            level_size = next_size;
        }
        Ok(Self {
            size,
            levels,
            version: next_revision(),
        })
    }
}

/// Multiplies the encoded channels by alpha, as browsers do. (The bitmaps of
/// glyphs are premultiplied in linear light instead.)
fn premultiply(rgba: &mut [u8]) {
    for texel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(texel[3]);
        for channel in &mut texel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
}

/// Scales an image to about half its size.
///
/// Each texel is sampled at its center with linear filtering, as a blit on the
/// GPU does, also where a side is odd.
fn scale(rgba: &[u8], from: UVec2, to: UVec2) -> Vec<u8> {
    let input = rgba.as_chunks::<4>().0;
    let texel = |x, y| Vec4::from_array(input[(y * from.x + x) as usize].map(f32::from));
    let mut output = Vec::with_capacity((to.x * to.y * 4) as usize);
    for y in 0..to.y {
        for x in 0..to.x {
            let center = (UVec2::new(x, y).as_vec2() + 0.5) * from.as_vec2() / to.as_vec2() - 0.5;
            let first = center.as_uvec2();
            let last = (first + 1).min(from - 1);
            let weight = center.fract();
            let row = |y| texel(first.x, y).lerp(texel(last.x, y), weight.x);
            let color = row(first.y).lerp(row(last.y), weight.y);
            output.extend(color.to_array().map(|channel| channel.round() as u8));
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mips_average_premultiplied_encoded_channels() {
        let mut file = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut file, 2, 1);
        encoder.set_color(::png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[255, 0, 0, 128, 0, 255, 0, 0])
            .unwrap();
        writer.finish().unwrap();
        assert!(UiImage::decode(&file, 1).is_err());
        let image = UiImage::decode(&file, 2).unwrap();
        assert_eq!(image.size, UVec2::new(2, 1));
        assert_eq!(image.levels[0], [128, 0, 0, 128, 0, 0, 0, 0]);
        assert_eq!(image.levels[1], [64, 0, 0, 64]);
    }
}
