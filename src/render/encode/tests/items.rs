//! Quads, their words and their batches.

use super::*;
use crate::ImageState;

#[test]
fn consecutive_items_of_one_pipeline_form_one_batch_in_list_order() {
    let encoded = encoded(
        "div { height: 10px } #a, #b { background: red } \
         #c { position: relative; background: blue; border: 1px solid green }",
        "<div id=\"a\"></div><div id=\"b\"></div><div>x</div><div>y</div><div id=\"c\">z</div>",
    );
    // Two fills and two texts. Then the fill, the border and the text of the
    // positioned box.
    assert_eq!(
        encoded.batches,
        [
            Batch::Quads {
                range: 0..2,
                image: None
            },
            Batch::Glyphs(0..2),
            Batch::Quads {
                range: 2..4,
                image: None
            },
            Batch::Glyphs(2..3),
        ]
    );
    assert_eq!(encoded.blocks.len(), 3);
    let blocks: Vec<u32> = encoded.glyphs.iter().map(|glyph| glyph.block).collect();
    assert_eq!(blocks, [0, 1, 2]);
    assert_eq!(encoded.quads[3].flags, QuadInstance::BORDER);
    assert_eq!(numbers(&encoded, 3, 4), [1.0; 4]);
    assert_eq!(encoded.quads[2].flags, 0);
}

#[test]
fn quads_take_the_items_rectangles_radii_premultiplied_encoded_colors_and_clips() {
    let encoded = encoded(
        "#o { overflow: hidden; width: 50px; height: 40px; margin: 3px } \
         #f { width: 100px; height: 20px; background: rgba(255, 102, 0, 0.6); border-radius: 4px 6px / 2px }",
        "<div id=\"o\"><div id=\"f\"></div></div>",
    );
    let [fill] = encoded.quads[..] else {
        panic!("{:?}", encoded.quads)
    };
    assert_eq!(fill.rect, [3.0, 3.0, 103.0, 23.0]);
    assert_eq!(fill.radii_x, [4.0, 6.0, 4.0, 6.0]);
    assert_eq!(fill.radii_y, [2.0; 4]);
    let alpha = 153.0 / 255.0;
    assert_eq!(
        fill.color,
        [alpha, 102.0 / 255.0 * alpha, 0.0, alpha],
        "encoded bytes, premultiplied, not linear"
    );
    assert_eq!(
        encoded.clips[fill.clip as usize].rect,
        [3.0, 3.0, 53.0, 43.0]
    );
    assert!(encoded.data.is_empty(), "a fill needs no words");
}

#[test]
fn a_borders_side_colors_are_premultiplied_encoded_bytes_in_side_order() {
    let encoded = encoded(
        "div { height: 10px; border: 2px solid rgba(0, 255, 0, 0.2); \
         border-left-color: rgba(255, 0, 0, 0.6); border-bottom-color: rgb(0, 0, 51) }",
        "<div></div>",
    );
    let words = numbers(&encoded, 0, 20);
    let (green, red) = (51.0 / 255.0, 153.0 / 255.0);
    assert_eq!(
        words[4..].as_chunks::<4>().0,
        [
            [0.0, green, 0.0, green],
            [0.0, green, 0.0, green],
            [0.0, 0.0, 51.0 / 255.0, 1.0],
            [red, 0.0, 0.0, red],
        ]
    );
    assert_eq!(words[..4], [2.0; 4]);
}

#[test]
fn a_document_of_colors_and_text_has_no_words_and_other_quads_only_pay_for_their_own() {
    let css = "body { background: rgb(1, 2, 3) } section { overflow: hidden; height: 30px } \
               div { background: red; border-radius: 5px; width: 40px; height: 20px } \
               p { background: blue content-box; padding: 3px } b { background: lime } \
               i { background: none, none; padding: 1px }";
    let body = "<section><div>text</div></section><p>a <b>b</b> <i>c</i></p>";
    let words = |extra: &str| encoded(&format!("{css} {extra}"), body).data.len();
    let plain = encoded(css, body);
    assert_eq!(plain.quads.len(), 4);
    assert!(plain.data.is_empty() && !plain.glyphs.is_empty());
    assert_eq!(words("p { border: 1px solid }"), 20);
    assert_eq!(words("b { background: linear-gradient(lime) }"), 6);
    let gradient = "linear-gradient(red, 40%, blue 60%, transparent)";
    // One stop for each of the three colors, and nine for the hint.
    let stops = 12;
    assert_eq!(
        words(&format!("b {{ background: {gradient} }}")),
        12 + 2 * stops
    );
    // All tiles are one quad.
    let tiled = format!("b {{ background: {gradient} 0 0 / 1px 1px, {gradient} space }}");
    assert_eq!(words(&tiled), 2 * (12 + 2 * stops));
    assert_eq!(words("b { background: linear-gradient(transparent) }"), 0);
}

#[test]
fn a_gradient_is_one_quad_in_the_batch_of_its_neighbors_with_its_tiles_and_colors_as_words() {
    let encoded = encoded(
        "div { width: 40px; height: 20px; border: 1px solid; \
         background: linear-gradient(90deg, red, rgba(0, 0, 255, 0.2)) 5px 0 / 10px 4px \
         padding-box space, lime }",
        "<div></div>",
    );
    assert_eq!(
        encoded.batches,
        [Batch::Quads {
            range: 0..3,
            image: None
        }]
    );
    let image = encoded.quads[1];
    assert_eq!(image.flags, QuadInstance::TILED | QuadInstance::LINEAR);
    assert_eq!(image.rect, [1.0, 1.0, 41.0, 21.0]);
    // Four tiles fit across and five down, without gaps.
    assert_eq!(numbers(&encoded, 1, 6), [1.0, 1.0, 10.0, 4.0, 10.0, 4.0]);
    let words = &encoded.data[image.data as usize + 6..][..10];
    let line = [0.1, 0.0, 0.0, 0.0];
    for (word, expected) in words.iter().zip(line) {
        assert!((f32::from_bits(*word) - expected).abs() < 1e-6, "{words:?}");
    }
    assert_eq!(words[4..6], [image.data + 12, 2]);
    assert_eq!(words[6], 0.0_f32.to_bits());
    assert_eq!(words[7].to_le_bytes(), [255, 0, 0, 255]);
    assert_eq!(words[8], 1.0_f32.to_bits());
    assert_eq!(words[9].to_le_bytes(), [0, 0, 255, 51]);
}

#[test]
fn an_image_batches_by_sampling_and_one_without_a_texture_is_left_out() {
    let mut document = painted(
        "body { margin: 0 } div { width: 40px; height: 20px; image-rendering: pixelated; \
         background: url(b.png), url(a.png) 5px 0 / 10px, red } p { margin: 0; height: 5px; \
         background: url(a.png) 3px 1px no-repeat }",
        "<div></div><p></p>",
        1.0,
    );
    let ids: Vec<ImageId> = document.images().map(|image| image.id).collect();
    for &id in &ids {
        let (width, height) = (4, 8);
        document.set_image(id, ImageState::Loaded { width, height });
    }
    document.paint();
    // The first is `b.png`.
    let available = |id| (id == ids[1]).then_some(id);
    let encoded = encode(&document, &mut GlyphCache::default(), true, &available);
    assert_eq!(
        encoded.batches,
        [
            Batch::Quads {
                range: 0..1,
                image: None
            },
            Batch::Quads {
                range: 1..2,
                image: Some((ids[1], Sampling::Pixelated))
            },
            Batch::Quads {
                range: 2..3,
                image: Some((
                    ids[1],
                    Sampling::Smooth {
                        repeat_x: false,
                        repeat_y: false
                    }
                ))
            }
        ]
    );
    let file = QuadInstance::TILED | QuadInstance::FILE;
    let flags: Vec<u32> = encoded.quads.iter().map(|quad| quad.flags).collect();
    assert_eq!(flags, [0, file | QuadInstance::PIXELATED, file]);
    assert_eq!(numbers(&encoded, 1, 6), [-5.0, 0.0, 10.0, 20.0, 10.0, 0.0]);
    assert_eq!(numbers(&encoded, 2, 6), [3.0, 21.0, 4.0, 8.0, 0.0, 0.0]);
    assert_eq!(encoded.data.len(), 12);
}

#[test]
fn a_shadow_is_one_quad_as_far_as_it_reaches_and_a_sharp_one_beside_the_box_a_fill() {
    let encoded = encoded(
        "div { width: 40px; height: 20px; \
         box-shadow: 100px 0 red, 1px 2px 4px 3px blue, 5px 0 red } \
         p { margin: 0; width: 10px; height: 10px; box-shadow: inset 1px 1px 2px red }",
        "<div></div><p></p>",
    );
    assert_eq!(
        encoded.batches,
        [Batch::Quads {
            range: 0..4,
            image: None
        }]
    );
    let quads: Vec<_> = encoded
        .quads
        .iter()
        .map(|quad| (quad.flags, quad.rect))
        .collect();
    let shadow = QuadInstance::SHADOW;
    assert_eq!(
        quads,
        [
            (shadow, [5.0, 0.0, 45.0, 20.0]),
            // The quad reaches past the shape by one and a half times the blur.
            (shadow, [-8.0, -7.0, 50.0, 31.0]),
            (0, [100.0, 0.0, 140.0, 20.0]),
            (shadow | QuadInstance::INSET, [0.0, 20.0, 10.0, 30.0]),
        ]
    );
    let mut words = [0.0; 18];
    words[..4].copy_from_slice(&[-2.0, -1.0, 44.0, 25.0]);
    words[6..8].copy_from_slice(&[40.0, 20.0]);
    words[16..].copy_from_slice(&[2.0, 2.0]);
    assert_eq!(numbers(&encoded, 1, 18), words);
    // A shadow without a blur. It has the shape of the fill.
    assert_eq!(numbers(&encoded, 0, 18)[16..], [0.0, 0.0]);
    assert_eq!(
        encoded.data.len(),
        3 * 18,
        "a sharp shadow beside its box needs no words"
    );
}

#[test]
fn encoding_keeps_the_display_lists_revision_and_an_empty_list_draws_nothing() {
    let document = painted("", "", 1.0);
    let encoded = encode(&document, &mut GlyphCache::default(), true, &|_| None);
    assert!(encoded.batches.is_empty() && encoded.quads.is_empty());
    assert_eq!(encoded.revision, document.display_list().revision);
}

#[test]
fn a_document_without_pixels_encodes_to_nothing() {
    let css = "body { margin: 0; font: 10px Ahem } div { background: red; border: 1px solid blue }";
    for (size, scale) in [((0.0, 48.0), 1.0), ((64.0, 0.0), 1.0), ((64.0, 48.0), 0.0)] {
        let document = painted_in(css, "<div>XX</div>", size, scale);
        let list = document.display_list();
        let encoded = encode(&document, &mut GlyphCache::default(), true, &|_| None);
        assert!(list.size.0 == 0 || list.size.1 == 0, "{:?}", list.size);
        assert_eq!(
            encoded,
            Encoded {
                size: list.size,
                revision: list.revision,
                ..Encoded::default()
            },
            "{size:?} at {scale}"
        );
    }
}
