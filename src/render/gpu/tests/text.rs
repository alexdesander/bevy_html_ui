//! Text, its decorations and bitmap glyphs.

use super::*;

#[test]
fn text_over_a_background_is_drawn_in_its_exact_color_and_clipped_by_overflow_hidden() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // Three squares of Ahem, 30 by 10 pixels in total. A box that is 15 pixels
    // wide clips them.
    let image = drawing.draw_body(
        "#o { overflow: hidden; width: 15px; background: rgb(250, 240, 230); color: rgb(32, 64, 128) }",
        "<div id=\"o\">XXX</div>",
    );
    let text = [32, 64, 128, 255];
    // The inside of each glyph, without the pixels at its edge.
    for (x, y) in (0..15).flat_map(|x| (0..10).map(move |y| (x, y))) {
        if (1..9).contains(&y) && ![0, 9, 10].contains(&x) {
            assert_eq!(image.at(x, y), text, "{x} {y}");
        }
    }
    let wrong = image.wrong(|x, y| {
        if x >= 15 || y >= 10 {
            CLEAR
        } else {
            image.at(x, y)
        }
    });
    assert!(wrong.is_empty(), "nothing outside the clip: {wrong:?}");
    drawing.finish();
}

#[test]
fn text_over_a_box_over_other_text_draws_only_its_own_glyphs() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // The second glyph batch starts after the instances of the first.
    let image = drawing.draw_body(
        "#a { color: black } div[id] { position: absolute; left: 0; top: 0 } \
         #b { width: 30px; height: 10px; z-index: 1; background: rgb(0, 0, 255) } \
         #c { left: 20px; z-index: 2; color: rgb(255, 0, 0) }",
        "<div>XX</div><div id=\"b\"></div><div id=\"c\">X</div>",
    );
    for (x, expected) in [
        (5, [0, 0, 255, 255]),
        (15, [0, 0, 255, 255]),
        (25, [255, 0, 0, 255]),
    ] {
        assert_eq!(image.at(x, 5), expected, "{x}");
    }
    drawing.finish();
}

#[test]
fn half_transparent_text_blends_with_its_background_on_encoded_values() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "div { background: white; color: rgba(100, 0, 0, 0.5) }",
        "<div>XX</div>",
    );
    // The alpha is 128. Red is 100 * 128 / 255 plus 255 * 127 / 255 of the
    // white. Linear values would give about 143.
    for (x, y) in [(2, 2), (5, 5), (15, 7)] {
        let [red, green, blue, alpha] = image.at(x, y);
        assert!(
            red.abs_diff(177) <= 1 && green.abs_diff(127) <= 1 && blue == green && alpha == 255,
            "{x} {y} {:?}",
            image.at(x, y)
        );
    }
    assert_eq!(image.at(30, 5), [255; 4]);
    drawing.finish();
}

#[test]
fn black_text_half_a_pixel_off_grid_draws_without_weight_boost() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "div { position: absolute; left: 2.5px; top: 2px; color: black }",
        "<div>XX</div>",
    );
    for x in [2, 22] {
        assert!(image.at(x, 6)[3].abs_diff(128) <= 2, "{:?}", image.at(x, 6));
    }
}

#[test]
fn linear_layers_and_plain_glyphs_both_draw_in_encoded_color() {
    use crate::render::text::{BlockRecord, GlyphInstance, emit::rect_instance};
    use glam::{Mat2, Vec2};
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let data = drawing.glyphs.data();
    let mut layer = rect_instance(
        [crate::render::glyph::srgb_to_linear(128), 0., 0., 1.],
        [0., 0., 4., 4.],
        data,
    );
    layer.flags = GlyphInstance::COLOR_LAYER;
    let plain = rect_instance([128. / 255., 0., 0., 1.], [4., 0., 4., 4.], data);
    let block = BlockRecord::screen(Vec2::new(8., 4.), Vec2::ZERO, Mat2::IDENTITY);
    let encoded = Encoded {
        size: (8, 4),
        glyphs: vec![layer, plain],
        blocks: vec![block],
        batches: vec![Batch::Glyphs(0..2)],
        ..Default::default()
    };
    let image = drawing.draw(&encoded);
    assert!(image.at(1, 1)[0].abs_diff(128) <= 1);
    assert_eq!(image.at(5, 1)[0], 128);
}

#[test]
fn an_underline_is_drawn_in_its_color_on_whole_pixel_rows_under_a_space() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let document = painted_in(
        "body { margin: 0; font: 10px Ahem } div { color: rgb(200, 30, 60) }",
        "<div><u>X X</u></div>",
        (64.0, 48.0),
        1.0,
    );
    // The place of the underline in the display list.
    let [line] = document
        .display_list()
        .items
        .iter()
        .flat_map(|item| match item {
            Item::Text { inline, origin, .. } => document
                .text_runs(inline.root, *origin, true)
                .of(*inline)
                .flat_map(|run| run.decorations.iter().map(|line| line.rect))
                .collect(),
            _ => Vec::new(),
        })
        .collect::<Vec<_>>()[..]
    else {
        panic!("one underline")
    };
    let (top, bottom) = (line.y, line.y + line.height);
    assert!(
        top.fract() == 0.0 && bottom > top && line.width == 30.0,
        "{line:?}"
    );
    let encoded = drawing.encode(&document);
    let image = drawing.draw(&encoded);
    // The space between the two glyphs holds only the underline.
    image.assert_all(|x, y| {
        let row = (top as u32..bottom as u32).contains(&y);
        if (10..20).contains(&x) && y < 12 && !row {
            CLEAR
        } else if (10..20).contains(&x) && row {
            [200, 30, 60, 255]
        } else {
            image.at(x, y)
        }
    });
    drawing.finish();
}

#[test]
fn an_underline_paints_under_its_glyphs_and_a_line_through_over_them() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // The `X` of Ahem fills the em box, from 0.8 em above the baseline to 0.2
    // em below. So both lines cross it. The lines have the color of their box.
    let document = painted_in(
        "body { margin: 0; font: 20px Ahem } span { color: rgb(255, 0, 0) } \
         #u { text-decoration: underline; color: rgb(0, 0, 255) } \
         #s { text-decoration: line-through; color: rgb(0, 0, 255) }",
        "<div id=\"u\"><span>X</span></div><div id=\"s\"><span>X</span></div>",
        (64.0, 48.0),
        1.0,
    );
    let lines: Vec<Rect> = document
        .display_list()
        .items
        .iter()
        .flat_map(|item| match item {
            Item::Text { inline, origin, .. } => document
                .text_runs(inline.root, *origin, true)
                .of(*inline)
                .flat_map(|run| run.decorations.iter().map(|line| line.rect))
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    let [under, through] = lines[..] else {
        panic!("two lines: {lines:?}")
    };
    // Both are within the rows of their glyph.
    assert!(
        under.y >= 0.0 && under.y + under.height <= 20.0,
        "{under:?}"
    );
    assert!(
        through.y >= 20.0 && through.y + through.height <= 40.0,
        "{through:?}"
    );
    let encoded = drawing.encode(&document);
    let image = drawing.draw(&encoded);
    let red = [255, 0, 0, 255];
    let blue = [0, 0, 255, 255];
    for x in 1..19 {
        for y in under.y as u32..(under.y + under.height) as u32 {
            assert_eq!(image.at(x, y), red, "underline at {x} {y}");
        }
        for y in through.y as u32..(through.y + through.height) as u32 {
            assert_eq!(image.at(x, y), blue, "line-through at {x} {y}");
        }
    }
    drawing.finish();
}

#[test]
fn glyphs_of_real_fonts_and_their_gradients_are_drawn_as_the_reference_draws_them() {
    use crate::render::testing::{GLYPHS, Rgba, check_glyphs, compare, decode_png, write_pictures};
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let encoded = drawing.encode_glyphs();
    let turned = encoded.blocks.iter().any(|block| block.matrix[0][1] != 0.0);
    let paints = encoded.glyphs.iter().filter(|glyph| glyph.paint != 0);
    assert!(turned && paints.count() > 60 && encoded.blocks.len() > 150);
    let expected = Rgba {
        width: encoded.size.0,
        height: encoded.size.1,
        rgba: reference_picture(&encoded, drawing.glyphs.data())
            .into_iter()
            .flat_map(|color| color.map(|part| (part * 255.0).round() as u8))
            .collect(),
    };
    // The browser suite compares with the file, which must be what the reference draws.
    let file = decode_png(GLYPHS, 512).unwrap();
    let stale = compare("glyphs.png", &file, &expected);
    if stale.difference > 1 {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-pictures");
        write_pictures(&dir, "glyphs", &expected, &file);
        panic!(
            "{}: copy target/ui-pictures/glyphs-expected.png",
            stale.message
        );
    }
    let texture = drawing.draw_glyphs();
    check_glyphs(drawing.read(&texture).texels, 0.01).unwrap();
    drawing.finish();
}

/// The glyphs of `encoded`, drawn by the CPU reference of the text shader and
/// blended in their order, as premultiplied RGBA.
fn reference_picture(encoded: &Encoded, data: &crate::render::glyph::GlyphData) -> Vec<[f32; 4]> {
    use crate::{
        paint::Transform,
        render::glyph::{bounds, reference},
        render::text::GlyphInstance,
    };
    let (width, height) = encoded.size;
    let mut picture = vec![[0.0_f32; 4]; (width * height) as usize];
    let encode = |value: f32| {
        if value <= 0.0031308 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        }
    };
    for glyph in &encoded.glyphs {
        // From em to pixels. The glyph gives the place, and the block turns it.
        let block = &encoded.blocks[glyph.block as usize].matrix;
        let half = [width as f32 * 0.5, height as f32 * 0.5];
        let pixel = |[x, y]: [f32; 2], w: f32| {
            [0, 1].map(|row| {
                (block[row][0] * x + block[row][1] * y + (block[row][3] + 1.0) * w) * half[row]
            })
        };
        let ([a, b], [c, d], [e, f]) = (
            pixel(glyph.x, 0.0),
            pixel(glyph.y, 0.0),
            pixel(glyph.origin, 1.0),
        );
        let forward = Transform([a, b, c, d, e, f]);
        let Some(Transform([a, b, c, d, e, f])) = forward.inverse() else {
            continue;
        };
        let blob = data.blob(glyph.glyph);
        let [left, bottom, right, top] = bounds(blob);
        let ems = [a.abs() + c.abs(), b.abs() + d.abs()];
        for (index, below) in picture.iter_mut().enumerate() {
            let x = (index as u32 % width) as f32 + 0.5;
            let y = (index as u32 / width) as f32 + 0.5;
            let em = [a * x + c * y + e, b * x + d * y + f];
            // Beyond the pixels around its box, a glyph covers nothing.
            if em[0] < left - ems[0]
                || em[0] > right + ems[0]
                || em[1] < bottom - ems[1]
                || em[1] > top + ems[1]
            {
                continue;
            }
            let mut color = match glyph.paint {
                0 => glyph.color,
                paint => reference::paint(data.blob(paint), em, glyph.color),
            };
            let covered = reference::coverage(blob, em, ems);
            color = color.map(|part| part * covered);
            let alpha = color[3];
            if glyph.flags & GlyphInstance::COLOR_LAYER != 0 && alpha > 0.0 {
                for part in &mut color[..3] {
                    *part = encode((*part / alpha).clamp(0.0, 1.0)) * alpha;
                }
            }
            for (below, part) in below.iter_mut().zip(color) {
                *below = part + *below * (1.0 - alpha);
            }
        }
    }
    picture
}

#[test]
fn bitmap_glyphs_keep_their_pixels_as_the_atlas_grows_to_its_last_page() {
    use parley::fontique::{Blob, FontInfoOverride};
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut fonts = crate::test_support::TestFonts::ahem();
    let mut hand = |drawing: &mut Drawing, family: &str| {
        let font = Blob::new(std::sync::Arc::new(font_test_data::NOTO_HANDWRITING_SBIX));
        let named = FontInfoOverride {
            family_name: Some(family),
            ..Default::default()
        };
        fonts.fonts.collection.register_fonts(font, Some(named));
        let css = format!("body {{ margin: 0; font: 64px {family} }}");
        let viewport = crate::Viewport {
            width: 96.0,
            height: 96.0,
            scale: 1.0,
        };
        let mut document = crate::test_support::new_document(&css, "\u{270d}", viewport);
        document.update(&mut fonts.env());
        drawing.encode(&document)
    };
    let first = hand(&mut drawing, "First");
    let shown = drawing.draw(&first);
    assert!(shown.wrong(|_, _| CLEAR).len() > 500);
    // Fills the rest of its page, and all other pages but the last.
    let blank = vec![0; 1000 * 1000 * 4];
    let atlas = drawing.glyphs.atlas_mut();
    assert_eq!(atlas.page_count(), 1);
    atlas.insert(840, 100, &blank[..840 * 100 * 4]).unwrap();
    atlas.insert(1000, 840, &blank[..1000 * 840 * 4]).unwrap();
    for pages in 2..=crate::render::glyph::MAX_ATLAS_PAGES {
        assert!(shown == drawing.draw(&first), "{pages}");
        let atlas = drawing.glyphs.atlas_mut();
        assert_eq!(atlas.page_count(), pages - 1);
        if pages < crate::render::glyph::MAX_ATLAS_PAGES {
            atlas.insert(1000, 1000, &blank).unwrap();
        }
    }
    let last = hand(&mut drawing, "Last");
    assert_eq!(
        drawing.glyphs.atlas_mut().page_count(),
        crate::render::glyph::MAX_ATLAS_PAGES
    );
    let last = drawing.draw(&last);
    assert!(
        last.wrong(|x, y| shown.at(x, y))
            .iter()
            .all(|&(x, y, color)| near(color, shown.at(x, y), 2))
    );
    assert!(shown == drawing.draw(&first));
    drawing.finish();
}
