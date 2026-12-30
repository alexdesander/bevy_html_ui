//! Decodes PNG files to RGBA with 8 bits per channel.
//!
//! [`decode_png`] is for images and recorded pictures. The bitmaps of glyphs
//! are decoded by the glyph code, which uses [`decoder`] and [`Samples`].
//!
//! `tools/ui-fixtures` compiles this file as a module of its own, so it uses
//! nothing else of the crate.

use std::io::Cursor;

use png::{ColorType, Decoder, DecodingError, Limits, Reader, Transformations};

/// A decoded image: 4 bytes per texel, red, green, blue and alpha, row
/// after row from the top.
#[derive(Debug, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decodes a PNG to 8-bit RGBA with straight alpha.
///
/// # Errors
/// If the file is no valid PNG, or if the image is wider or higher than
/// `max_size`. The size is checked before anything is decoded.
pub fn decode_png(file: &[u8], max_size: u32) -> Result<Rgba, String> {
    let malformed = |error: DecodingError| format!("the PNG is malformed: {error}");
    let reader = decoder(file, Limits::default())
        .read_info()
        .map_err(malformed)?;
    let (width, height) = reader.info().size();
    if width > max_size || height > max_size {
        return Err(format!(
            "the image is {width}x{height}: larger than the limit of {max_size}"
        ));
    }
    let samples = Samples::read(reader).map_err(|error| match error {
        SamplesError::Malformed(error) => malformed(error),
        SamplesError::Layout(reason) => reason.into(),
    })?;
    Ok(Rgba {
        width,
        height,
        rgba: samples.into_rgba(),
    })
}

/// A decoder that gives 8 bits per channel, with palettes and transparent
/// colors expanded.
///
/// It skips text and color profiles, which nothing here uses, instead of
/// buffering them. `limits` bounds what it buffers of other chunks.
pub fn decoder(file: &[u8], limits: Limits) -> Decoder<Cursor<&[u8]>> {
    let mut decoder = Decoder::new_with_limits(Cursor::new(file), limits);
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(Transformations::normalize_to_color8());
    decoder
}

/// The samples of an image, 8 bits each, at the start of a buffer that has
/// room for RGBA.
///
/// The texels are widened to RGBA in place, so the image is in memory only
/// once.
pub struct Samples {
    buffer: Vec<u8>,
    /// Samples per texel, 1 to 4: gray, gray and alpha, RGB or RGBA.
    channels: usize,
}

/// Why the samples of an image cannot be read.
pub enum SamplesError {
    Malformed(DecodingError),
    /// The decoder does not give what [`decoder`] asked for.
    Layout(&'static str),
}

impl Samples {
    /// Decodes the image of a reader that [`decoder`] made.
    pub fn read(mut reader: Reader<Cursor<&[u8]>>) -> Result<Self, SamplesError> {
        let (width, height) = reader.info().size();
        let channels = match reader.output_color_type().0 {
            ColorType::Grayscale => 1,
            ColorType::GrayscaleAlpha => 2,
            ColorType::Rgb => 3,
            ColorType::Rgba => 4,
            ColorType::Indexed => {
                return Err(SamplesError::Layout("the PNG's palette was not expanded"));
            }
        };
        let texels = width as usize * height as usize;
        let mut buffer = vec![0; texels * 4];
        let length = reader
            .output_buffer_size()
            .filter(|&length| length == texels * channels)
            .ok_or(SamplesError::Layout("the PNG has an unexpected layout"))?;
        reader
            .next_frame(&mut buffer[..length])
            .map_err(SamplesError::Malformed)?;
        Ok(Self { buffer, channels })
    }

    /// The texels as RGBA with straight alpha.
    pub fn into_rgba(self) -> Vec<u8> {
        if self.channels == 4 {
            self.buffer
        } else {
            self.map_rgba(|texel| texel)
        }
    }

    /// The texels as RGBA, each changed by `convert`, which gets it with
    /// straight alpha.
    pub fn map_rgba(self, convert: impl Fn([u8; 4]) -> [u8; 4]) -> Vec<u8> {
        let Self {
            mut buffer,
            channels,
        } = self;
        // Last texel first, so no texel is overwritten before it is read.
        for index in (0..buffer.len() / 4).rev() {
            let texel = &buffer[index * channels..][..channels];
            let straight = match *texel {
                [gray] => [gray, gray, gray, 255],
                [gray, alpha] => [gray, gray, gray, alpha],
                [red, green, blue] => [red, green, blue, 255],
                [red, green, blue, alpha] => [red, green, blue, alpha],
                _ => unreachable!("texels have 1 to 4 samples"),
            };
            buffer[index * 4..][..4].copy_from_slice(&convert(straight));
        }
        buffer
    }
}

#[cfg(test)]
mod tests {
    use png::{BitDepth, Encoder};

    use super::*;

    fn png(width: u32, height: u32, color: ColorType, depth: BitDepth, data: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = Encoder::new(&mut file, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if color == ColorType::Indexed {
            encoder.set_palette(vec![10, 20, 30, 40, 50, 60]);
            encoder.set_trns(vec![255, 128]);
        }
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        file
    }

    fn decoded(color: ColorType, depth: BitDepth, data: &[u8]) -> Vec<u8> {
        let image = decode_png(&png(2, 1, color, depth, data), 16).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        image.rgba
    }

    #[test]
    fn every_png_layout_decodes_to_straight_rgba8() {
        let eight = BitDepth::Eight;
        assert_eq!(
            decoded(ColorType::Rgba, eight, &[1, 2, 3, 4, 5, 6, 7, 8]),
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
        assert_eq!(
            decoded(ColorType::Rgb, eight, &[1, 2, 3, 5, 6, 7]),
            [1, 2, 3, 255, 5, 6, 7, 255]
        );
        assert_eq!(
            decoded(ColorType::Grayscale, eight, &[9, 200]),
            [9, 9, 9, 255, 200, 200, 200, 255]
        );
        assert_eq!(
            decoded(ColorType::GrayscaleAlpha, eight, &[9, 100, 200, 0]),
            [9, 9, 9, 100, 200, 200, 200, 0]
        );
        assert_eq!(
            decoded(ColorType::Indexed, eight, &[1, 0]),
            [40, 50, 60, 128, 10, 20, 30, 255]
        );
        // 16 bits keep their high byte.
        assert_eq!(
            decoded(
                ColorType::Grayscale,
                BitDepth::Sixteen,
                &[0x12, 0x34, 0xAB, 0xCD]
            ),
            [0x12, 0x12, 0x12, 255, 0xAB, 0xAB, 0xAB, 255]
        );
        // One bit per texel: black and white.
        assert_eq!(
            decoded(ColorType::Grayscale, BitDepth::One, &[0b0100_0000]),
            [0, 0, 0, 255, 255, 255, 255, 255]
        );
    }

    #[test]
    fn an_image_over_the_size_limit_is_an_error() {
        let file = png(2, 1, ColorType::Grayscale, BitDepth::Eight, &[0, 0]);
        assert!(decode_png(&file, 2).is_ok());
        let error = decode_png(&file, 1).unwrap_err();
        assert!(error.contains("2x1"), "{error}");
    }

    #[test]
    fn a_file_that_is_no_png_is_an_error() {
        assert!(decode_png(b"not a png", 16).is_err());
        let file = png(2, 1, ColorType::Rgba, BitDepth::Eight, &[0; 8]);
        assert!(decode_png(&file[..file.len() - 20], 16).is_err());
    }
}
