//! Groups that are pictures, and the passes that draw them.

use super::{painted_in, *};

/// Encodes a document of `size` pixels.
fn encoded(css: &str, body: &str, size: (f32, f32)) -> Encoded {
    let css = format!("body {{ margin: 0; font: 10px Ahem }} div {{ position: absolute }} {css}");
    let document = painted_in(&css, body, size, 1.0);
    encode(&document, &mut GlyphCache::default(), true, &|_| None)
}

/// For each pass: its depth, whether it clears, and the areas that it draws
/// into.
fn passes(encoded: &Encoded) -> Vec<(usize, bool, Vec<[u32; 4]>)> {
    encoded
        .passes
        .iter()
        .map(|pass| {
            let areas = pass.segments.iter().map(|segment| segment.area).collect();
            (pass.depth, pass.clear, areas)
        })
        .collect()
}

#[test]
fn a_single_box_fades_without_a_texture() {
    let encoded = encoded(
        "div { width: 8px; height: 8px } #a { background: rgb(255, 0, 0); opacity: 0.5 } \
         #b { border: 1px solid rgb(0, 255, 0); opacity: 0.25 } \
         #c { background: linear-gradient(red, blue); opacity: 0.75 }",
        "<div id=\"a\"></div><div id=\"b\"></div><div id=\"c\"></div>",
        (64.0, 64.0),
    );
    assert_eq!((encoded.passes.len(), encoded.surfaces.len()), (0, 0));
    assert_eq!(
        encoded.batches,
        [Batch::Quads {
            range: 0..3,
            image: None
        }]
    );
    let colors: Vec<_> = encoded.quads.iter().map(|quad| quad.color).collect();
    assert_eq!(colors, [[0.5, 0.0, 0.0, 0.5], [0.25; 4], [0.75; 4]]);
}

#[test]
fn fifty_groups_beside_each_other_take_two_passes_and_one_batch_shows_them() {
    let encoded = encoded(
        "section { position: relative; float: none; opacity: 0.5; height: 4px; width: 20px; \
         background: red; border: 1px solid blue }",
        &"<section></section>".repeat(50),
        (40.0, 400.0),
    );
    let passes = passes(&encoded);
    assert_eq!(passes.len(), 2);
    assert_eq!((passes[0].0, passes[0].1, passes[0].2.len()), (1, true, 50));
    assert_eq!((passes[1].0, passes[1].1), (0, true));
    assert_eq!(
        encoded.passes[1].segments[0].batches,
        [Batch::Quads {
            range: 0..50,
            image: None
        }]
    );
    // Groups are side by side if there is room, and never overlap.
    let areas = &passes[0].2;
    for (index, [x, y, width, height]) in areas.iter().enumerate() {
        assert!(x + width <= 40 && y + height <= 400);
        for [left, top, across, down] in &areas[..index] {
            let apart = left + across <= *x || x + width <= *left;
            assert!(apart || top + down <= *y || y + height <= *top);
        }
    }
}

#[test]
fn a_group_is_as_large_as_what_it_shows_within_its_clips_and_the_document() {
    let css = "#a { left: -20px; top: 5px; width: 500px; height: 10px; opacity: 0.5; background: red; border: 1px solid } \
               #b { left: 2px; top: 20px; width: 10px; height: 10px; overflow: hidden } \
               #c { left: 4px; top: 3px; width: 50px; height: 50px; background: red; border: 1px solid; opacity: 0.5 } \
               #d { left: 200px; width: 10px; height: 10px; background: red; border: 1px solid; opacity: 0.5 }";
    let encoded = encoded(
        css,
        "<div id=\"a\"></div><div id=\"b\"><div id=\"c\"></div></div><div id=\"d\"></div>",
        (100.0, 50.0),
    );
    assert_eq!(
        passes(&encoded),
        [
            (1, true, vec![[0, 0, 100, 12], [0, 12, 6, 7]]),
            (0, true, vec![[0, 0, 100, 50]]),
        ]
    );
    assert_eq!(encoded.passes[0].segments[1].origin, [6.0, 23.0 - 12.0]);
    assert_eq!(encoded.surfaces, [(100, 19)]);
}

#[test]
fn a_full_texture_ends_the_pass_that_shows_it_which_goes_on_after_it_is_drawn_again() {
    let body = "<div class=\"g\"><div class=\"g\"></div></div>".repeat(3);
    let encoded = encoded(
        ".g { width: 60px; height: 30px; opacity: 0.5; background: red; border: 1px solid }",
        &body,
        (64.0, 48.0),
    );
    let order: Vec<_> = passes(&encoded)
        .iter()
        .map(|(depth, clear, areas)| (*depth, *clear, areas.len()))
        .collect();
    assert_eq!(
        order,
        [
            (2, true, 1),
            (1, true, 1),
            (0, true, 1),
            (2, true, 1),
            (1, true, 1),
            (0, false, 1),
            (2, true, 1),
            (1, true, 1),
            (0, false, 1),
        ]
    );
    for &(width, height) in &encoded.surfaces {
        assert!(width <= 64 && height <= 48);
    }
}
