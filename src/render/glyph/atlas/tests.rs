use super::*;
use crate::render::glyph::color_math::{linear_to_srgb, srgb_to_linear};

/// A simpler [`mip_levels`], without its shortcuts. Both must give the same
/// bytes.
pub(in crate::render::glyph) fn mip_levels_oracle(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Vec<Vec<u8>> {
    let (mut cell_width, mut cell_height) = (align(width) as usize, align(height) as usize);
    let (width, height) = (width as usize, height as usize);
    let mut linear = vec![[0.0f32; 4]; cell_width * cell_height];
    for row in 0..height {
        for column in 0..width {
            let texel = &rgba[(row * width + column) * 4..][..4];
            linear[row * cell_width + column] = [
                srgb_to_linear(texel[0]),
                srgb_to_linear(texel[1]),
                srgb_to_linear(texel[2]),
                f32::from(texel[3]) / 255.0,
            ];
        }
    }
    let mut levels = Vec::with_capacity(ATLAS_MIP_LEVELS as usize);
    loop {
        levels.push(
            linear
                .iter()
                .flat_map(|texel| {
                    [
                        linear_to_srgb(texel[0]),
                        linear_to_srgb(texel[1]),
                        linear_to_srgb(texel[2]),
                        (texel[3].clamp(0.0, 1.0) * 255.0).round() as u8,
                    ]
                })
                .collect(),
        );
        if levels.len() == ATLAS_MIP_LEVELS as usize {
            return levels;
        }
        let (next_width, next_height) = (cell_width / 2, cell_height / 2);
        linear = (0..next_width * next_height)
            .map(|index| {
                let (row, column) = (index / next_width * 2, index % next_width * 2);
                let mut sum = [0.0; 4];
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let texel = linear[(row + dy) * cell_width + column + dx];
                    for channel in 0..4 {
                        sum[channel] += texel[channel];
                    }
                }
                sum.map(|channel| channel / 4.0)
            })
            .collect();
        (cell_width, cell_height) = (next_width, next_height);
    }
}

/// An opaque image of one color.
fn solid(width: u32, height: u32, texel: [u8; 4]) -> Vec<u8> {
    texel.repeat((width * height) as usize)
}

fn insert(atlas: &mut Atlas, width: u32, height: u32) -> Option<AtlasRegion> {
    atlas.insert(width, height, &solid(width, height, [255; 4]))
}

#[test]
fn cells_start_at_8_8_aligned_with_gutters() {
    let mut atlas = Atlas::default();
    let first = insert(&mut atlas, 13, 20).unwrap();
    assert_eq!((first.page, first.x, first.y), (0, 8, 8));
    assert_eq!((first.width, first.height), (13, 20));
    // 13 is padded to 16, then 8 texels of gutter.
    let second = insert(&mut atlas, 5, 3).unwrap();
    assert_eq!((second.x, second.y), (32, 8));
    let third = insert(&mut atlas, 1, 1).unwrap();
    assert_eq!((third.x, third.y), (48, 8));
}

#[test]
fn a_taller_cell_opens_a_shelf_below_the_gutter() {
    let mut atlas = Atlas::default();
    insert(&mut atlas, 10, 10).unwrap();
    let tall = insert(&mut atlas, 10, 20).unwrap();
    // The first shelf is 16 high, so the next starts at 8 + 16 + 8.
    assert_eq!((tall.x, tall.y), (8, 32));
    // A short cell goes on the lowest shelf that holds it.
    let short = insert(&mut atlas, 4, 4).unwrap();
    assert_eq!((short.x, short.y), (32, 8));
}

#[test]
fn a_full_page_opens_the_next_and_16_pages_are_the_limit() {
    let mut atlas = Atlas::default();
    // 1000 rounds up to 1000 (a multiple of 8): one per page, as two
    // would need 8 + 1000 + 8 + 1000 + 8 texels.
    for page in 0..MAX_ATLAS_PAGES {
        let region = atlas.insert(1000, 8, &solid(1000, 8, [0; 4])).unwrap();
        assert_eq!((region.page, region.x, region.y), (page, 8, 8));
        // Fill the rest of the page's height.
        let rest = atlas.insert(1000, 992, &solid(1000, 992, [0; 4])).unwrap();
        assert_eq!((rest.page, rest.y), (page, 24));
    }
    assert_eq!(atlas.page_count(), MAX_ATLAS_PAGES);
    let uploads = atlas.drain_uploads().count();
    assert_eq!(insert(&mut atlas, 1, 1), None);
    assert_eq!(atlas.page_count(), MAX_ATLAS_PAGES);
    assert_eq!(uploads, 2 * 16 * ATLAS_MIP_LEVELS as usize);
    assert_eq!(atlas.drain_uploads().count(), 0);
}

#[test]
fn empty_oversized_and_mismatched_images_are_refused() {
    let mut atlas = Atlas::default();
    assert_eq!(atlas.insert(0, 4, &[]), None);
    assert_eq!(atlas.insert(4, 0, &[]), None);
    assert_eq!(insert(&mut atlas, 1009, 1), None);
    assert_eq!(insert(&mut atlas, 1, 1009), None);
    assert_eq!(atlas.insert(2, 2, &[0; 15]), None);
    assert_eq!(atlas.page_count(), 0);
    assert_eq!(atlas.drain_uploads().count(), 0);
    // The largest that fits leaves a gutter on each side.
    let largest = insert(&mut atlas, 1008, 1008).unwrap();
    assert_eq!((largest.x, largest.y), (8, 8));
}

#[test]
fn uploads_cover_the_padded_cell_at_every_level() {
    let mut atlas = Atlas::default();
    insert(&mut atlas, 8, 16).unwrap();
    atlas.drain_uploads();
    let region = insert(&mut atlas, 17, 9).unwrap();
    let uploads: Vec<AtlasUpload> = atlas.drain_uploads().collect();
    let sizes: Vec<_> = uploads
        .iter()
        .map(|upload| {
            assert_eq!(upload.pixels.len() as u32, upload.width * upload.height * 4);
            (
                upload.level,
                upload.x,
                upload.y,
                upload.width,
                upload.height,
            )
        })
        .collect();
    assert_eq!(region.x, 24);
    assert_eq!(
        sizes,
        [
            (0, 24, 8, 24, 16),
            (1, 12, 4, 12, 8),
            (2, 6, 2, 6, 4),
            (3, 3, 1, 3, 2)
        ]
    );
}

#[test]
fn a_2_by_2_block_averages_in_linear_light() {
    // Black and white average to linear 0.5, which encodes to 188.
    let mut image = Vec::new();
    for value in [0, 255, 255, 0] {
        image.extend([value, value, value, 255]);
    }
    let mut padded = vec![0u8; 8 * 8 * 4];
    for row in 0..8 {
        for column in 0..8 {
            let source = (row % 2 * 2 + column % 2) * 4;
            padded[(row * 8 + column) * 4..][..4].copy_from_slice(&image[source..][..4]);
        }
    }
    let levels = mip_levels(8, 8, &padded);
    assert_eq!(&levels[1][..4], &[188, 188, 188, 255]);
    assert_eq!(linear_to_srgb(0.5), 188);
    assert_eq!(levels[3], [188, 188, 188, 255]);
}

#[test]
fn an_odd_size_is_padded_with_transparent_texels() {
    // 3 × 3 opaque white in an 8 × 8 cell.
    let levels = mip_levels(3, 3, &solid(3, 3, [255; 4]));
    let sizes: Vec<usize> = levels.iter().map(Vec::len).collect();
    assert_eq!(sizes, [8 * 8 * 4, 4 * 4 * 4, 2 * 2 * 4, 4]);
    let level1 = |x: usize, y: usize| &levels[1][(y * 4 + x) * 4..][..4];
    assert_eq!(level1(0, 0), [255; 4]);
    // Half white, half transparent: premultiplied linear 0.5 everywhere.
    assert_eq!(level1(1, 0), [188, 188, 188, 128]);
    assert_eq!(level1(1, 1), [137, 137, 137, 64]);
    // The padding stays exactly zero.
    assert_eq!(level1(2, 0), [0; 4]);
    assert_eq!(level1(3, 3), [0; 4]);
    assert!(levels[0][(3 * 4)..(8 * 4)].iter().all(|&byte| byte == 0));
    assert!(levels[0][(3 * 8 * 4)..].iter().all(|&byte| byte == 0));
    // 9 white texels of 64.
    let alpha = (9.0f32 / 64.0 * 255.0).round() as u8;
    assert_eq!(levels[3][3], alpha);
}

#[test]
fn mip_levels_match_the_per_texel_conversion_on_random_images() {
    let mut seed = 0x9E37_79B9u32;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for (width, height) in [
        (1, 1),
        (3, 5),
        (8, 8),
        (13, 20),
        (64, 1),
        (1, 64),
        (127, 129),
    ] {
        // Clear, opaque, and anything in between, with any color.
        for clear_share in [0, 1, 2] {
            let rgba: Vec<u8> = (0..width * height)
                .flat_map(|_| {
                    let texel = random().to_le_bytes();
                    match random() % 4 {
                        kind if kind < clear_share => [0; 4],
                        3 => [texel[0], texel[1], texel[2], 255],
                        _ => texel,
                    }
                })
                .collect();
            assert_eq!(
                mip_levels(width, height, &rgba),
                mip_levels_oracle(width, height, &rgba),
                "{width} × {height}, {clear_share} in 4 clear"
            );
        }
    }
}
