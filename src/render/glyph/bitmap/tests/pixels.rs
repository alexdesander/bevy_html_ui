//! The color of the texels: premultiplied in linear light, from PNG and BGRA
//! images, and their mip levels.

use std::io::Cursor;

use png::{ColorType, Transformations};
use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    bitmap::{BitmapData, BitmapGlyph},
};

use super::{CBDT_DIAMOND, assert_bounds, cbdt_subtables, decode::FORMATS, prepare};
use crate::render::glyph::{
    atlas::{mip_levels, tests::mip_levels_oracle},
    bitmap::decode::{convert_bgra, decode_png, png_size, premultiply},
    color_math::{linear_to_srgb, srgb_to_linear},
    tests::{SBIX_HAND, glyph_ids, hand_png, noise_png},
};

#[test]
fn pixels_are_premultiplied_in_linear_light() {
    let (result, _, upload) = prepare(font_test_data::NOTO_HANDWRITING_SBIX, SBIX_HAND);
    result.unwrap().unwrap();
    let upload = upload.unwrap();
    // The image straight from the PNG decoder.
    let mut decoder = png::Decoder::new(Cursor::new(hand_png()));
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().unwrap();
    assert_eq!(reader.output_color_type().0, ColorType::Rgba);
    let mut straight = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut straight).unwrap();
    // A partly transparent colored texel.
    let index = straight
        .as_chunks::<4>()
        .0
        .iter()
        .position(|texel| (64..192).contains(&texel[3]) && texel[0] != texel[2])
        .unwrap();
    let texel = &straight[index * 4..][..4];
    let (x, y) = (index % 128, index / 128);
    let stored = &upload.pixels[(y * upload.width as usize + x) * 4..][..4];
    let alpha = f64::from(texel[3]) / 255.0;
    let expected = [0, 1, 2].map(|channel| {
        let encoded = f64::from(texel[channel]) / 255.0;
        let linear = ((encoded + 0.055) / 1.055).powf(2.4) * alpha;
        let encoded = 1.055 * linear.powf(1.0 / 2.4) - 0.055;
        (encoded * 255.0).round() as u8
    });
    assert_eq!(&stored[..3], &expected, "texel {texel:?} at ({x}, {y})");
    assert_eq!(stored[3], texel[3]);
    // Darker than premultiplying the encoded values would be.
    assert!(stored[0] > (f64::from(texel[0]) * alpha) as u8);
}

#[test]
fn bgra_images_are_converted_to_rgba_premultiplied_in_linear_light() {
    // Opaque blue, half-transparent white (premultiplied: 128) and clear.
    let bgra = [255, 0, 0, 255, 128, 128, 128, 128, 0, 0, 0, 0];
    let rgba = convert_bgra(&bgra, 3, 1).unwrap();
    assert_eq!(rgba, [0, 0, 255, 255, 188, 188, 188, 128, 0, 0, 0, 0]);
    assert!(convert_bgra(&bgra, 2, 2).is_err());
}

#[test]
fn a_cbdt_bgra_image_is_converted_and_a_short_one_refused() {
    // The CBDT test font with every strike's images read as byte-aligned
    // data with small metrics (image format 1), so the bytes that follow
    // each glyph's metrics are its BGRA texels.
    let font = FontRef::new(font_test_data::CBDT).unwrap();
    let start = |bytes: &[u8]| bytes.as_ptr() as usize - font_test_data::CBDT.as_ptr() as usize;
    let mut bytes = font_test_data::CBDT.to_vec();
    for (_, header) in cbdt_subtables() {
        assert_eq!(&bytes[header + 2..header + 4], &[0, 17]);
        bytes[header + 3] = 1;
    }
    // Too short: 78 × 103 texels need 32136 bytes, so there is no
    // image to use (skrifa does not return one).
    let (result, _, upload) = prepare(&bytes, CBDT_DIAMOND);
    assert!(!matches!(result, Ok(Some(_))), "{result:?}");
    assert_eq!(upload, None);

    // The 128 ppem diamond made 3 × 2 texels: its metrics (height, width,
    // bearing x and y, advance) and then the texels in place of the PNG's
    // length field and first bytes.
    let strike = font.bitmap_strikes().get(2).unwrap();
    let BitmapData::Png(png) = strike.get(GlyphId::new(CBDT_DIAMOND)).unwrap().data else {
        unreachable!("the diamond is a PNG")
    };
    let metrics = start(png) - 4 - 5;
    assert_eq!(&bytes[metrics..metrics + 4], &[103, 78, 12, 103]);
    bytes[metrics..metrics + 2].copy_from_slice(&[2, 3]);
    // Opaque blue, half-transparent white, clear; opaque red, green and
    // a red brighter than its alpha (premultiplied data out of range).
    let bgra = [
        [255, 0, 0, 255],
        [128, 128, 128, 128],
        [0, 0, 0, 0],
        [0, 0, 255, 255],
        [0, 255, 0, 255],
        [0, 0, 200, 100],
    ];
    bytes[metrics + 5..metrics + 5 + 24].copy_from_slice(&bgra.concat());
    let (result, blob, upload) = prepare(&bytes, CBDT_DIAMOND);
    result.unwrap().unwrap();
    // 3 × 2 texels at 128 ppem, the top-left corner (12, 103) pixels
    // from the origin.
    assert_bounds(
        &blob,
        [12.0 / 128.0, 101.0 / 128.0, 15.0 / 128.0, 103.0 / 128.0],
    );
    let upload = upload.unwrap();
    assert_eq!((upload.width, upload.height), (8, 8));
    let row = |y: usize| &upload.pixels[y * 8 * 4..][..3 * 4];
    assert_eq!(row(0), [0, 0, 255, 255, 188, 188, 188, 128, 0, 0, 0, 0]);
    assert_eq!(row(1), [255, 0, 0, 255, 0, 255, 0, 255, 168, 0, 0, 100]);
}

/// A simpler [`premultiply`], which converts every channel to linear light and
/// back whatever the alpha is. Both must give the same texel.
fn premultiply_oracle([red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
    let opacity = f32::from(alpha) / 255.0;
    let channel = |value: u8| linear_to_srgb(srgb_to_linear(value) * opacity);
    [channel(red), channel(green), channel(blue), alpha]
}

#[test]
fn premultiplying_matches_the_per_texel_conversion_for_every_value_and_alpha() {
    // The channels are converted alike and apart, so this is every texel.
    for alpha in 0..=255 {
        for value in 0..=255 {
            let texel = [value, 255 - value, value / 2, alpha];
            assert_eq!(premultiply(texel), premultiply_oracle(texel), "{texel:?}");
        }
    }
}

#[test]
fn the_test_fonts_bitmaps_and_noise_get_the_mip_levels_of_the_per_texel_conversion() {
    let mut images = Vec::new();
    for bytes in [font_test_data::CBDT, font_test_data::NOTO_HANDWRITING_SBIX] {
        let font = FontRef::new(bytes).unwrap();
        for glyph in glyph_ids(&font) {
            for strike in font.bitmap_strikes().iter() {
                if let Some(BitmapGlyph {
                    data: BitmapData::Png(png),
                    ..
                }) = strike.get(glyph)
                {
                    let (width, height) = png_size(png).unwrap();
                    images.push((width, height, decode_png(png).unwrap()));
                }
            }
        }
    }
    assert!(images.len() > 2);
    for (color_type, depth, key) in FORMATS {
        let png = noise_png([37, 23], color_type, depth, false, key, &[]);
        images.push((37, 23, decode_png(&png).unwrap()));
    }
    for (width, height, rgba) in &images {
        assert_eq!(
            mip_levels(*width, *height, rgba),
            mip_levels_oracle(*width, *height, rgba),
            "{width} × {height}"
        );
    }
}
