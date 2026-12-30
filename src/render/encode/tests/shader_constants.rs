//! The constants that both the shaders and Rust define.

use super::*;

#[test]
fn every_shader_constant_equals_the_rust_constant_it_mirrors() {
    use crate::render::glyph;
    let mirrors = [
        ("QUAD_BORDER", QuadInstance::BORDER),
        ("QUAD_TILED", QuadInstance::TILED),
        ("QUAD_LINEAR", QuadInstance::LINEAR),
        ("QUAD_RADIAL", QuadInstance::RADIAL),
        ("QUAD_FILE", QuadInstance::FILE),
        ("QUAD_PIXELATED", QuadInstance::PIXELATED),
        ("QUAD_SLICED", QuadInstance::SLICED),
        ("QUAD_SHADOW", QuadInstance::SHADOW),
        ("QUAD_INSET", QuadInstance::INSET),
        ("QUAD_GROUP", QuadInstance::GROUP),
        ("QUAD_UNCLIPPED", QuadInstance::UNCLIPPED),
        ("QUAD_UNTRANSFORMED", QuadInstance::UNTRANSFORMED),
        (
            "STORAGE_GAME",
            crate::plugin::textures::UiTextureEncoding::GAME,
        ),
        (
            "STORAGE_LINEAR",
            crate::plugin::textures::UiTextureEncoding::LINEAR,
        ),
        (
            "STORAGE_STRAIGHT",
            crate::plugin::textures::UiTextureEncoding::STRAIGHT,
        ),
        ("SLUG_HEADER_WORDS", glyph::HEADER_WORDS as u32),
        ("SLUG_HORIZONTAL_BANDS_SHIFT", glyph::HORIZONTAL_BANDS_SHIFT),
        ("SLUG_VERTICAL_BANDS_SHIFT", glyph::VERTICAL_BANDS_SHIFT),
        ("SLUG_BAND_OFFSET_SHIFT", glyph::BAND_OFFSET_SHIFT),
        ("SLUG_BAND_COUNT_MASK", glyph::BAND_COUNT_MASK),
        ("SLUG_MAX_BANDS", glyph::MAX_BANDS as u32),
        (
            "SLUG_MAX_CURVES_PER_BAND",
            glyph::MAX_CURVES_PER_BAND as u32,
        ),
        ("SLUG_MAX_STOPS", glyph::MAX_STOPS as u32),
        ("SLUG_PAINT_HEADER_WORDS", glyph::PAINT_HEADER_WORDS as u32),
        ("SLUG_PAINT_STOP_WORDS", glyph::PAINT_STOP_WORDS as u32),
        ("SLUG_PAINT_EXTEND_SHIFT", glyph::PAINT_EXTEND_SHIFT),
        ("SLUG_PAINT_STOPS_SHIFT", glyph::PAINT_STOPS_SHIFT),
        ("SLUG_PAINT_RADIAL", glyph::PAINT_RADIAL),
        ("SLUG_PAINT_SWEEP", glyph::PAINT_SWEEP),
        ("SLUG_EXTEND_REPEAT", glyph::EXTEND_REPEAT),
        ("SLUG_EXTEND_REFLECT", glyph::EXTEND_REFLECT),
        ("COLOR_LAYER", GlyphInstance::COLOR_LAYER),
        ("BITMAP", glyph::BITMAP),
        ("BITMAP_PAGE_SHIFT", glyph::BITMAP_PAGE_SHIFT),
    ];
    let mut found = Vec::new();
    for line in [
        include_str!("../../shaders/ui.wgsl"),
        include_str!("../../shaders/slug.wgsl"),
        include_str!("../../shaders/text.wgsl"),
    ]
    .into_iter()
    .flat_map(str::lines)
    {
        if !line.contains(": u32 = ") {
            continue;
        }
        let Some(definition) = line.trim().strip_prefix("const ") else {
            continue;
        };
        let (name, value) = definition
            .trim_end_matches(';')
            .split_once(": u32 = ")
            .unwrap_or_else(|| panic!("cannot read {line:?}"));
        let value: u32 = value
            .parse()
            .unwrap_or_else(|_| panic!("cannot read the value of {name}"));
        let Some(&(_, expected)) = mirrors.iter().find(|(mirror, _)| *mirror == name) else {
            panic!("{name} mirrors no Rust constant in this test");
        };
        assert_eq!(value, expected, "{name}");
        found.push(name);
    }
    for (name, _) in mirrors {
        assert!(found.contains(&name), "{name} is not in the shader");
    }
}
