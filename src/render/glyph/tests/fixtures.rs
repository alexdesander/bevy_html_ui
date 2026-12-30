//! Fonts and PNG files made byte by byte: changed font tables, sbix tables, and
//! PNGs in every layout.

/// The sbix test font's U+270D, 128 × 128 texels at 109 ppem.
pub(crate) const SBIX_HAND: u32 = 7;

/// The data of `font`'s `tag` table.
pub(crate) fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let word = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().unwrap()) as usize;
    let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
    (0..count).map(|index| 12 + 16 * index).find_map(|record| {
        let (offset, length) = (word(record + 8), word(record + 12));
        (&font[record..record + 4] == tag).then(|| &font[offset..offset + length])
    })
}

/// `font` with tables set (`Some`) or dropped (`None`), leaked.
pub(crate) fn with_tables(font: &[u8], changes: &[([u8; 4], Option<&[u8]>)]) -> &'static [u8] {
    let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let mut tables: std::collections::BTreeMap<[u8; 4], Vec<u8>> = (0..count)
        .map(|index| {
            let tag: [u8; 4] = font[12 + 16 * index..][..4].try_into().unwrap();
            (tag, table(font, &tag).unwrap().to_vec())
        })
        .collect();
    for (tag, table) in changes {
        match table {
            Some(table) => tables.insert(*tag, table.to_vec()),
            None => tables.remove(tag),
        };
    }
    // The search fields after the count are not read.
    let mut out = font[..4].to_vec();
    out.extend((tables.len() as u16).to_be_bytes());
    out.extend([0; 6]);
    let mut data = Vec::new();
    for (tag, table) in &tables {
        out.extend(tag);
        out.extend([0; 4]);
        out.extend(((12 + 16 * tables.len() + data.len()) as u32).to_be_bytes());
        out.extend((table.len() as u32).to_be_bytes());
        data.extend(table);
        data.resize(data.len().next_multiple_of(4), 0);
    }
    out.extend(data);
    Box::leak(out.into_boxed_slice())
}

/// The number of glyphs of `font`, from its maxp table.
pub(crate) fn glyph_count(font: &[u8]) -> u16 {
    let maxp = table(font, b"maxp").unwrap();
    u16::from_be_bytes([maxp[4], maxp[5]])
}

/// An sbix table with one strike at `ppem`, for a font of `glyph_count` glyphs.
///
/// Only `glyphs` have an image: `png`, with its bottom-left corner `origin`
/// pixels from the origin of the glyph.
pub(crate) fn sbix_table(
    glyph_count: u16,
    ppem: u16,
    glyphs: &[u16],
    origin: [i16; 2],
    png: &[u8],
) -> Vec<u8> {
    let mut table = vec![0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 12];
    table.extend(ppem.to_be_bytes());
    table.extend(72u16.to_be_bytes());
    let first = 4 + 4 * (u32::from(glyph_count) + 1);
    let record = 8 + png.len() as u32;
    for index in 0..=glyph_count {
        let before = glyphs.iter().filter(|&&glyph| glyph < index).count() as u32;
        table.extend((first + before * record).to_be_bytes());
    }
    for _ in glyphs {
        table.extend(origin[0].to_be_bytes());
        table.extend(origin[1].to_be_bytes());
        table.extend(b"png ");
        table.extend(png);
    }
    table
}

/// The sbix test font with other strikes, which only have an image of the hand.
///
/// Each entry of `strikes` gives the ppem, the origin of the image in pixels
/// from that of the glyph, and the PNG.
pub(crate) fn sbix_font(strikes: &[(u16, [i16; 2], &[u8])]) -> &'static [u8] {
    let font = font_test_data::NOTO_HANDWRITING_SBIX;
    let count = glyph_count(font);
    // The strikes of one-strike tables, after their 12-byte headers.
    let bodies: Vec<Vec<u8>> = strikes
        .iter()
        .map(|&(ppem, origin, png)| {
            sbix_table(count, ppem, &[SBIX_HAND as u16], origin, png)[12..].to_vec()
        })
        .collect();
    let mut table = vec![0, 1, 0, 1];
    table.extend((strikes.len() as u32).to_be_bytes());
    let mut offset = 8 + 4 * strikes.len();
    for body in &bodies {
        table.extend((offset as u32).to_be_bytes());
        offset += body.len();
    }
    table.extend(bodies.concat());
    with_tables(font, &[(*b"sbix", Some(&table))])
}

/// The PNG CRC-32 of `bytes`.
pub(crate) fn crc(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                crc >> 1 ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// A PNG chunk: its length, `kind`, `data` and CRC.
pub(crate) fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut chunk = (data.len() as u32).to_be_bytes().to_vec();
    chunk.extend(kind);
    chunk.extend(data);
    chunk.extend(crc(&chunk[4..]).to_be_bytes());
    chunk
}

/// Encodes a PNG of `color_type` with `depth` bits per sample.
///
/// The texel (x, y) has the samples `texel(x, y)`. `interlaced` is Adam7.
/// `chunks` (PLTE, tRNS) come before the only IDAT chunk, which holds
/// uncompressed deflate blocks.
pub(crate) fn encode_png(
    [width, height]: [u32; 2],
    color_type: u8,
    depth: u8,
    interlaced: bool,
    texel: &dyn Fn(u32, u32) -> Vec<u16>,
    chunks: &[(&[u8; 4], Vec<u8>)],
) -> Vec<u8> {
    let passes: &[(u32, u32, u32, u32)] = if interlaced {
        &[
            (0, 0, 8, 8),
            (4, 0, 8, 8),
            (0, 4, 4, 8),
            (2, 0, 4, 4),
            (0, 2, 2, 4),
            (1, 0, 2, 2),
            (0, 1, 1, 2),
        ]
    } else {
        &[(0, 0, 1, 1)]
    };
    let mut raw = Vec::new();
    for &(x0, y0, dx, dy) in passes {
        if x0 >= width || y0 >= height {
            continue;
        }
        for y in (y0..height).step_by(dy as usize) {
            // No filter, then the samples packed most significant first.
            raw.push(0);
            let (mut bits, mut filled) = (0u32, 0);
            for x in (x0..width).step_by(dx as usize) {
                for sample in texel(x, y) {
                    match depth {
                        16 => raw.extend(sample.to_be_bytes()),
                        8 => raw.push(sample as u8),
                        _ => {
                            bits = bits << depth | u32::from(sample);
                            filled += u32::from(depth);
                            if filled == 8 {
                                raw.push(bits as u8);
                                (bits, filled) = (0, 0);
                            }
                        }
                    }
                }
            }
            if filled > 0 {
                raw.push((bits << (8 - filled)) as u8);
            }
        }
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(0xFFFF).collect();
    for (index, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(index + 1 == blocks.len()));
        zlib.extend((block.len() as u16).to_le_bytes());
        zlib.extend((!(block.len() as u16)).to_le_bytes());
        zlib.extend(*block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    zlib.extend((b << 16 | a).to_be_bytes());

    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([depth, color_type, 0, 0, u8::from(interlaced)]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend(png_chunk(b"IHDR", &header));
    for (kind, data) in chunks {
        png.extend(png_chunk(kind, data));
    }
    png.extend(png_chunk(b"IDAT", &zlib));
    png.extend(png_chunk(b"IEND", &[]));
    png
}

/// A PNG of `size` with random samples of `color_type` at `depth`.
///
/// An indexed image has a full palette with a partial tRNS. With `key`, a gray
/// or RGB image has a tRNS key that some texel matches. `chunks` come after
/// those.
pub(crate) fn noise_png(
    size: [u32; 2],
    color_type: u8,
    depth: u8,
    interlaced: bool,
    key: bool,
    chunks: &[(&[u8; 4], Vec<u8>)],
) -> Vec<u8> {
    let samples = match color_type {
        2 => 3,
        4 => 2,
        6 => 4,
        _ => 1,
    };
    let random = |x: u32, y: u32, index: u32| {
        let mut seed = (y * 7919 + x) * 5 + index + 1;
        seed = seed.wrapping_mul(2_654_435_761);
        seed ^= seed >> 15;
        seed = seed.wrapping_mul(2_246_822_519);
        seed ^ seed >> 13
    };
    let mask = if depth == 16 {
        0xFFFF
    } else {
        (1u32 << depth) - 1
    };
    let texel = move |x: u32, y: u32| -> Vec<u16> {
        (0..samples)
            .map(|index| (random(x, y, index) & mask) as u16)
            .collect()
    };
    let mut all: Vec<(&[u8; 4], Vec<u8>)> = Vec::new();
    if color_type == 3 {
        let entries = 1usize << depth;
        all.push((
            b"PLTE",
            (0..entries * 3).map(|i| (i * 89 % 256) as u8).collect(),
        ));
        all.push((
            b"tRNS",
            (0..entries / 2).map(|i| (i * 37 % 256) as u8).collect(),
        ));
    } else if key && (color_type == 0 || color_type == 2) {
        let values = texel(size[0] / 2, size[1] / 2);
        all.push((
            b"tRNS",
            values.iter().flat_map(|v| v.to_be_bytes()).collect(),
        ));
    }
    all.extend(chunks.iter().cloned());
    encode_png(size, color_type, depth, interlaced, &texel, &all)
}

/// Inserts a chunk into a PNG, right before its first IDAT chunk or, if
/// `after_image`, right before IEND.
pub(crate) fn with_chunk(png: &[u8], after_image: bool, kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let tag: &[u8; 4] = if after_image { b"IEND" } else { b"IDAT" };
    let at = png.windows(4).position(|window| window == tag).unwrap() - 4;
    [&png[..at], &png_chunk(kind, data), &png[at..]].concat()
}

/// A PNG whose header claims another size, with a matching checksum.
pub(crate) fn png_claiming(png: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut png = png.to_vec();
    png[16..20].copy_from_slice(&width.to_be_bytes());
    png[20..24].copy_from_slice(&height.to_be_bytes());
    let crc = crc(&png[12..29]);
    png[29..33].copy_from_slice(&crc.to_be_bytes());
    png
}
