//! Decoding PNGs of every layout.

use std::io::Cursor;

use png::ColorType;
use skrifa::{
    FontRef, MetadataProvider,
    bitmap::{BitmapData, BitmapGlyph},
};

use super::{prepare, rgba_png};
use crate::render::glyph::{
    GlyphError,
    bitmap::decode::{decode_png, png_size, premultiply},
    tests::{SBIX_HAND, encode_png, glyph_ids, noise_png, sbix_font, with_chunk},
};

/// The texels of a PNG as RGBA with straight alpha, expanded here instead of by
/// the decoder.
///
/// Low depths are scaled, palettes are looked up, tRNS is matched on the full
/// samples, and 16 bits keep their high byte.
fn reference_rgba(png: &[u8]) -> Vec<[u8; 4]> {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut raw = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut raw).unwrap();
    let info = reader.info();
    let (width, height) = info.size();
    let depth = info.bit_depth as u32;
    let color = info.color_type;
    // PLTE and tRNS as the file has them, not as the decoder keeps them.
    let chunk = |kind: &[u8; 4]| {
        let mut at = 8;
        while at + 8 <= png.len() {
            let length = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            if &png[at + 4..at + 8] == kind {
                return png[at + 8..at + 8 + length].to_vec();
            }
            at += 12 + length;
        }
        Vec::new()
    };
    let (palette, trns) = (chunk(b"PLTE"), chunk(b"tRNS"));
    let samples = color.samples() as u32;
    let stride = (width * samples * depth).div_ceil(8) as usize;
    let sample = |x: u32, y: u32, index: u32| -> u32 {
        let row = &raw[y as usize * stride..][..stride];
        let bit = ((x * samples + index) * depth) as usize;
        match depth {
            16 => u32::from(u16::from_be_bytes([row[bit / 8], row[bit / 8 + 1]])),
            8 => u32::from(row[bit / 8]),
            _ => u32::from(row[bit / 8]) >> (8 - depth as usize - bit % 8) & ((1 << depth) - 1),
        }
    };
    let to8 = |value: u32| match depth {
        16 => (value >> 8) as u8,
        _ => (value * 255 / ((1 << depth) - 1)) as u8,
    };
    let key = |index: usize| u32::from(u16::from_be_bytes([trns[2 * index], trns[2 * index + 1]]));
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| match color {
            ColorType::Grayscale => {
                let gray = sample(x, y, 0);
                let alpha = if !trns.is_empty() && gray == key(0) {
                    0
                } else {
                    255
                };
                [to8(gray), to8(gray), to8(gray), alpha]
            }
            ColorType::GrayscaleAlpha => {
                let gray = to8(sample(x, y, 0));
                [gray, gray, gray, to8(sample(x, y, 1))]
            }
            ColorType::Rgb => {
                let rgb = [0, 1, 2].map(|index| sample(x, y, index));
                let clear = !trns.is_empty() && rgb == [key(0), key(1), key(2)];
                let [red, green, blue] = rgb.map(to8);
                [red, green, blue, if clear { 0 } else { 255 }]
            }
            ColorType::Rgba => [0, 1, 2, 3].map(|index| to8(sample(x, y, index))),
            ColorType::Indexed => {
                let entry = sample(x, y, 0) as usize;
                let rgb = &palette[entry * 3..][..3];
                [rgb[0], rgb[1], rgb[2], *trns.get(entry).unwrap_or(&255)]
            }
        })
        .collect()
}

/// Asserts that `decode_png` gives the texels of [`reference_rgba`],
/// premultiplied.
///
/// They must be exactly those of [`premultiply`], and within one step of a
/// conversion in double precision.
fn assert_decodes_like_the_reference(png: &[u8], name: &str) {
    let rgba = decode_png(png).unwrap_or_else(|error| panic!("{name}: {error}"));
    let straight = reference_rgba(png);
    assert_eq!(rgba.len(), straight.len() * 4, "{name}");
    for (index, (texel, straight)) in rgba.as_chunks::<4>().0.iter().zip(&straight).enumerate() {
        assert_eq!(
            *texel,
            premultiply(*straight),
            "{name}: texel {index} of {straight:?}"
        );
        let alpha = f64::from(straight[3]) / 255.0;
        for channel in 0..3 {
            let encoded = f64::from(straight[channel]) / 255.0;
            let linear = if encoded <= 0.04045 {
                encoded / 12.92
            } else {
                ((encoded + 0.055) / 1.055).powf(2.4)
            } * alpha;
            let encoded = if linear <= 0.003_130_8 {
                linear * 12.92
            } else {
                1.055 * linear.powf(1.0 / 2.4) - 0.055
            };
            let expected = encoded * 255.0;
            assert!(
                (f64::from(texel[channel]) - expected).abs() <= 1.0,
                "{name}: texel {index} of {straight:?}: {texel:?}"
            );
        }
    }
}

/// Every color type and bit depth that PNG allows, and whether there is a tRNS
/// key.
pub(super) const FORMATS: [(u8, u8, bool); 22] = [
    (0, 1, false),
    (0, 2, false),
    (0, 4, false),
    (0, 8, false),
    (0, 16, false),
    (0, 1, true),
    (0, 4, true),
    (0, 8, true),
    (0, 16, true),
    (2, 8, false),
    (2, 16, false),
    (2, 8, true),
    (2, 16, true),
    (3, 1, false),
    (3, 2, false),
    (3, 4, false),
    (3, 8, false),
    (4, 8, false),
    (4, 16, false),
    (6, 8, false),
    (6, 16, false),
    (0, 2, true),
];

#[test]
fn low_depths_palettes_keys_and_16_bits_decode_to_the_encoded_texels() {
    // Gray 2 with a tRNS key, indexed 2 with a partial tRNS and RGBA 16
    // whose high bytes count, with each texel's straight RGBA worked out
    // from its samples.
    let level = |x: u32, y: u32| ((y * 5 + x) % 4) as u16;
    let palette = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [9, 9, 9]];
    type Texels = Box<dyn Fn(u32, u32) -> Vec<u16>>;
    type Straight = Box<dyn Fn(u32, u32) -> [u8; 4]>;
    type Case = (
        &'static str,
        u8,
        u8,
        Texels,
        Straight,
        Vec<(&'static [u8; 4], Vec<u8>)>,
    );
    let cases: [Case; 3] = [
        (
            "gray 2 with tRNS",
            0,
            2,
            Box::new(move |x, y| vec![level(x, y)]),
            Box::new(move |x, y| {
                let gray = (level(x, y) * 85) as u8;
                [gray, gray, gray, if level(x, y) == 1 { 0 } else { 255 }]
            }),
            vec![(b"tRNS", vec![0, 1])],
        ),
        (
            "indexed 2",
            3,
            2,
            Box::new(move |x, y| vec![level(x, y)]),
            Box::new(move |x, y| {
                let entry = usize::from(level(x, y));
                let [red, green, blue] = palette[entry];
                [red, green, blue, [0, 128, 255, 255][entry]]
            }),
            vec![(b"PLTE", palette.concat()), (b"tRNS", vec![0, 128])],
        ),
        (
            "rgba 16",
            6,
            16,
            Box::new(|x, y| {
                [x * 0x3101, y * 0x5501, 0xFFFF, (x + y) * 0x2010]
                    .map(|v| v as u16)
                    .to_vec()
            }),
            Box::new(|x, y| [x * 0x31, y * 0x55, 255, (x + y) * 0x20].map(|v| v as u8)),
            vec![],
        ),
    ];
    for (name, color_type, depth, texel, straight, chunks) in &cases {
        for interlaced in [false, true] {
            let png = encode_png([5, 3], *color_type, *depth, interlaced, texel, chunks);
            let name = format!("{name}, interlaced {interlaced}");
            let rgba = decode_png(&png).unwrap_or_else(|error| panic!("{name}: {error}"));
            let expected: Vec<u8> = (0..15)
                .flat_map(|index| premultiply(straight(index % 5, index / 5)))
                .collect();
            assert_eq!(rgba, expected, "{name}");
        }
    }
}

#[test]
fn widening_in_place_matches_an_independent_conversion_at_every_size() {
    for (color_type, depth, key) in FORMATS {
        for size in [[1, 1], [7, 5], [1, 256], [256, 1], [255, 3], [256, 256]] {
            for interlaced in [false, true] {
                let png = noise_png(size, color_type, depth, interlaced, key, &[]);
                let name = format!(
                    "type {color_type}, depth {depth}, key {key}, {size:?}, interlaced {interlaced}"
                );
                assert_decodes_like_the_reference(&png, &name);
            }
        }
    }
}

#[test]
fn ancillary_chunks_before_and_after_the_image_leave_its_texels_alone() {
    // A stored zlib stream of "hi", with its Adler-32.
    let zlib = [
        0x78, 0x01, 1, 2, 0, 0xFD, 0xFF, b'h', b'i', 0, 0x01, 0x3B, 0x00, 0xD2,
    ];
    let zlib = [&zlib[..9], &(315u32 << 16 | 210).to_be_bytes()].concat();
    let named = |name: &[u8], rest: &[u8]| [name, b"\0", rest].concat();
    let big_text = named(b"Comment", &vec![b'x'; 200_000]);
    // RGBA 16, indexed 4, gray 1 and RGB 8 (the last two with a tRNS key).
    for (color_type, depth) in [(6u8, 16u8), (3, 4), (0, 1), (2, 8)] {
        let png = noise_png([37, 23], color_type, depth, true, true, &[]);
        let reference = decode_png(&png).unwrap();
        let samples = match color_type {
            2 => 3,
            6 => 4,
            _ => 1,
        };
        let significant = vec![depth.min(8); samples];
        let background = match color_type {
            3 => vec![1],
            0 => vec![0, 1],
            _ => vec![0; 6],
        };
        let mut chunks: Vec<(&[u8; 4], Vec<u8>)> = vec![
            (b"tEXt", named(b"Title", b"emoji")),
            (b"tEXt", big_text.clone()),
            (b"zTXt", named(b"Comment", &[&[0][..], &zlib].concat())),
            (b"iTXt", named(b"Title", b"\0\0en\0Titel\0emoji")),
            (b"iCCP", named(b"profile", &[&[0][..], &zlib].concat())),
            (b"eXIf", b"MM\0*\0\0\0\x08\0\0".to_vec()),
            (b"gAMA", 45455u32.to_be_bytes().to_vec()),
            (
                b"cHRM",
                [31270u32, 32900, 64000, 33000, 30000, 60000, 15000, 6000]
                    .iter()
                    .flat_map(|v| v.to_be_bytes())
                    .collect(),
            ),
            (b"sRGB", vec![0]),
            (b"sBIT", significant),
            (b"bKGD", background),
            (b"pHYs", [0, 0, 11, 19, 0, 0, 11, 19, 1].to_vec()),
            (b"tIME", [7, 234, 11, 16, 12, 0, 0].to_vec()),
            (b"sPLT", named(b"few", &[8, 1, 2, 3, 4, 0, 5])),
            (b"cICP", vec![1, 13, 0, 1]),
            (b"mDCV", vec![0; 24]),
            (b"cLLI", vec![0; 8]),
            (b"abCd", vec![0xAB; 1000]),
            (b"vpAg", vec![0; 9]),
        ];
        if color_type == 3 {
            chunks.push((b"hIST", vec![0; 2 * 16]));
        }
        for (kind, data) in &chunks {
            for after_image in [false, true] {
                let name = format!(
                    "type {color_type}: {} {}",
                    String::from_utf8_lossy(*kind),
                    if after_image { "after" } else { "before" }
                );
                let png = with_chunk(&png, after_image, kind, data);
                let rgba = decode_png(&png).unwrap_or_else(|error| panic!("{name}: {error}"));
                assert_eq!(rgba, reference, "{name}");
            }
        }
        // All of them at once, before and after.
        let mut all = png.clone();
        for (kind, data) in &chunks {
            all = with_chunk(&all, false, kind, data);
            all = with_chunk(&all, true, kind, data);
        }
        assert_eq!(
            decode_png(&all).unwrap(),
            reference,
            "all, type {color_type}"
        );
    }
}

#[test]
fn the_test_fonts_bitmaps_decode_like_the_reference() {
    for (name, bytes) in [
        ("CBDT", font_test_data::CBDT),
        ("sbix", font_test_data::NOTO_HANDWRITING_SBIX),
    ] {
        let font = FontRef::new(bytes).unwrap();
        let mut checked = 0;
        for glyph in glyph_ids(&font) {
            // Each strike's image straight through `decode_png`.
            for strike in font.bitmap_strikes().iter() {
                if let Some(BitmapGlyph {
                    data: BitmapData::Png(png),
                    ..
                }) = strike.get(glyph)
                {
                    assert_decodes_like_the_reference(png, &format!("{name} {glyph}"));
                    checked += 1;
                }
            }
            // The chosen one through `prepare_bitmap`, inside its cell.
            let (result, _, upload) = prepare(bytes, glyph.to_u32());
            let Ok(Some(_)) = result else { continue };
            let upload = upload.unwrap();
            let largest = font
                .bitmap_strikes()
                .iter()
                .filter_map(|strike| strike.get(glyph))
                .max_by(|a, b| a.ppem_y.total_cmp(&b.ppem_y))
                .unwrap();
            let BitmapData::Png(png) = largest.data else {
                unreachable!()
            };
            let (width, _) = png_size(png).unwrap();
            let expected = reference_rgba(png);
            for (index, straight) in expected.iter().enumerate() {
                let (x, y) = (index % width as usize, index / width as usize);
                let at = (y * upload.width as usize + x) * 4;
                assert_eq!(
                    upload.pixels[at..at + 4],
                    premultiply(*straight),
                    "{name} {glyph}"
                );
            }
        }
        assert!(checked > 0, "{name}");
    }
}

#[test]
fn a_truncated_png_never_decodes_to_other_texels() {
    for interlaced in [false, true] {
        let png = rgba_png([5, 3], interlaced);
        let (result, _, upload) = prepare(sbix_font(&[(109, [4, -27], &png)]), SBIX_HAND);
        result.unwrap().unwrap();
        let full = upload.unwrap().pixels;
        // The last samples end 4 bytes (the Adler-32) before the IDAT data.
        let idat = png.windows(4).position(|window| window == b"IDAT").unwrap();
        let idat_length = u32::from_be_bytes(png[idat - 4..idat].try_into().unwrap());
        let rows_end = idat + 4 + idat_length as usize - 4;
        for length in 0..png.len() {
            let (result, _, upload) =
                prepare(sbix_font(&[(109, [4, -27], &png[..length])]), SBIX_HAND);
            match result {
                // Shorter than its header: no image skrifa can see.
                Ok(None) => assert!(length < 24, "{length}"),
                Err(GlyphError::Bitmap(_)) => assert_eq!(upload, None),
                Ok(Some(_)) => {
                    assert!(length >= rows_end, "{length} of {}", png.len());
                    assert_eq!(upload.unwrap().pixels, full, "{length}");
                }
                Err(error) => panic!("{length}: {error}"),
            }
        }
    }
}
