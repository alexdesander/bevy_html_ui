//! Gradients.

use crate::render::glyph::{
    GlyphData,
    format::{
        EXTEND_PAD, EXTEND_REFLECT, EXTEND_REPEAT, MAX_STOPS, PAINT_LINEAR, PAINT_RADIAL,
        PAINT_STOP_WORDS, PAINT_STOPS_SHIFT, PAINT_SWEEP,
    },
    reference::paint,
    tests::{BLACK, WHITE, assert_invalid, assert_near, gray, paint_blob},
};

#[track_caller]
fn assert_paint(blob: &[u32], em: [f32; 2], expected: [f32; 4]) {
    assert_near(
        &paint(blob, em, WHITE),
        &expected,
        1e-4,
        &format!("at {em:?}"),
    );
}

/// A paint blob from black to white.
fn black_to_white(kind: u32, extend: u32, parameters: [f32; 4]) -> Vec<u32> {
    paint_blob(kind, extend, parameters, 0, &[(0.0, BLACK), (1.0, WHITE)])
}

#[test]
fn a_linear_paint_follows_x_with_each_extend_mode() {
    for (extend, samples) in [
        (
            EXTEND_PAD,
            [(-0.5, 0.0), (0.25, 0.25), (1.5, 1.0), (-7.0, 0.0)],
        ),
        (
            EXTEND_REPEAT,
            [(1.25, 0.25), (-0.25, 0.75), (2.5, 0.5), (-3.75, 0.25)],
        ),
        (
            EXTEND_REFLECT,
            [(1.25, 0.75), (-0.25, 0.25), (2.25, 0.25), (-1.75, 0.25)],
        ),
    ] {
        let blob = black_to_white(PAINT_LINEAR, extend, [0.0; 4]);
        for (x, level) in samples {
            // y does not matter.
            assert_paint(&blob, [x, 3.0], gray(level));
        }
    }
}

#[test]
fn a_radial_paint_finds_the_largest_circle_through_the_sample() {
    // Concentric, radius 0 to 1.
    for (extend, samples) in [
        (EXTEND_PAD, [(0.5, 0.5), (2.0, 1.0)]),
        (EXTEND_REPEAT, [(0.5, 0.5), (1.25, 0.25)]),
        (EXTEND_REFLECT, [(0.5, 0.5), (1.25, 0.75)]),
    ] {
        let blob = black_to_white(PAINT_RADIAL, extend, [0.0, 0.0, 0.0, 1.0]);
        assert_paint(&blob, [0.0, 0.0], BLACK);
        for (distance, level) in samples {
            assert_paint(&blob, [0.0, -distance], gray(level));
            assert_paint(&blob, [distance * 0.6, distance * 0.8], gray(level));
        }
    }
    // Two circles of radius 0.5 two apart: a strip, drawn by the circle
    // furthest along where two cover a sample.
    let strip = black_to_white(PAINT_RADIAL, EXTEND_PAD, [2.0, 0.0, 0.5, 0.5]);
    assert_paint(&strip, [1.0, 0.0], gray(0.75));
    assert_paint(&strip, [1.0, 0.4], gray(0.65));
    assert_eq!(paint(&strip, [1.0, 1.0], WHITE), [0.0; 4]);
    // A negative start radius: only the part of the cone with a radius counts.
    let negative = black_to_white(PAINT_RADIAL, EXTEND_PAD, [0.0, 0.0, -1.0, 1.0]);
    assert_paint(&negative, [0.5, 0.0], gray(0.75));
    // Identical circles draw nothing; touching circles one half of the plane.
    let identical = black_to_white(PAINT_RADIAL, EXTEND_PAD, [0.0, 0.0, 0.5, 0.5]);
    for em in [[0.0, 0.0], [0.5, 0.0], [3.0, 1.0]] {
        assert_eq!(paint(&identical, em, WHITE), [0.0; 4], "at {em:?}");
    }
    let touching = black_to_white(PAINT_RADIAL, EXTEND_PAD, [0.5, 0.0, 0.5, 1.0]);
    assert_paint(&touching, [0.5, 0.0], BLACK);
    assert_paint(&touching, [1.5, 0.0], WHITE);
    assert_eq!(paint(&touching, [-1.0, 0.0], WHITE), [0.0; 4]);
}

#[test]
fn a_sweep_paint_turns_from_its_start_angle_with_a_seam_at_zero() {
    // A quarter turn wide from a quarter turn: t is 4 × angle − 1.
    for (extend, samples) in [
        (
            EXTEND_PAD,
            [([0.0, 1.0], 0.0), ([-1.0, 0.0], 1.0), ([-1.0, 1.0], 0.5)],
        ),
        (
            EXTEND_REPEAT,
            [([0.0, -1.0], 0.0), ([1.0, -1.0], 0.5), ([-1.0, 1.0], 0.5)],
        ),
        (
            EXTEND_REFLECT,
            [([0.0, -1.0], 0.0), ([1.0, -1.0], 0.5), ([-1.0, -1.0], 0.5)],
        ),
    ] {
        let blob = black_to_white(PAINT_SWEEP, extend, [0.25, 4.0, 0.0, 0.0]);
        for (em, level) in samples {
            assert_paint(&blob, em, gray(level));
        }
    }
    // One full turn: the colors meet at the seam along +x.
    let turn = black_to_white(PAINT_SWEEP, EXTEND_PAD, [0.0, 1.0, 0.0, 0.0]);
    assert_paint(&turn, [1.0, 0.001], gray(0.001 / std::f32::consts::TAU));
    assert_paint(
        &turn,
        [1.0, -0.001],
        gray(1.0 - 0.001 / std::f32::consts::TAU),
    );
    assert_paint(&turn, [0.0, 0.0], BLACK);
}

#[test]
fn stops_are_interpolated_premultiplied() {
    // Opaque red to transparent blue: halfway is half-transparent red, not purple.
    let blob = paint_blob(
        PAINT_LINEAR,
        EXTEND_PAD,
        [0.0; 4],
        0,
        &[(0.0, [1.0, 0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, 1.0, 0.0])],
    );
    assert_paint(&blob, [0.5, 0.0], [0.5, 0.0, 0.0, 0.5]);
    // Stops at the same offset: the first below it, the last at and above.
    let blob = paint_blob(
        PAINT_LINEAR,
        EXTEND_PAD,
        [0.0; 4],
        0,
        &[
            (0.0, BLACK),
            (0.5, [1.0, 0.0, 0.0, 1.0]),
            (0.5, [0.0, 0.0, 1.0, 1.0]),
            (1.0, WHITE),
        ],
    );
    assert_paint(&blob, [0.25, 0.0], [0.5, 0.0, 0.0, 1.0]);
    assert_paint(&blob, [0.5, 0.0], [0.0, 0.0, 1.0, 1.0]);
    assert_paint(&blob, [0.75, 0.0], [0.5, 0.5, 1.0, 1.0]);
}

#[test]
fn masked_stops_take_the_text_color_and_its_alpha_fades_the_paint() {
    let blob = paint_blob(
        PAINT_LINEAR,
        EXTEND_PAD,
        [0.0; 4],
        0b10,
        &[(0.0, BLACK), (1.0, [0.0, 0.0, 0.0, 0.5])],
    );
    // Half-transparent green text.
    let text = [0.0, 0.5, 0.0, 0.5];
    assert_eq!(paint(&blob, [0.0, 0.0], text), [0.0, 0.0, 0.0, 0.5]);
    assert_eq!(paint(&blob, [1.0, 0.0], text), [0.0, 0.25, 0.0, 0.25]);
    assert_eq!(paint(&blob, [1.0, 0.0], [0.0; 4]), [0.0; 4]);
}

#[test]
fn paint_stays_finite_and_in_range_for_extreme_samples() {
    let blobs = [PAINT_LINEAR, PAINT_RADIAL, PAINT_SWEEP].map(|kind| {
        paint_blob(
            kind,
            EXTEND_REFLECT,
            [0.5, 1e30, 0.1, 1e-30],
            0b1,
            &[(0.0, BLACK), (1.0, WHITE)],
        )
    });
    for blob in &blobs {
        for value in [f32::MAX, -f32::MAX, 1e30, -1e-30, 0.0, -0.0] {
            for em in [[value, 0.35], [0.12, value], [value, value]] {
                for text in [WHITE, [1.0, 1.0, 1.0, 1e-40], [0.0; 4]] {
                    let color = paint(blob, em, text);
                    assert!(
                        color.iter().all(|channel| (0.0..=1.0).contains(channel)),
                        "{color:?} at {em:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_paint_blob_holds_up_to_the_stop_limit_and_masks_its_last_stop() {
    // Grays from black, evenly spaced, the last one masked.
    let stops: Vec<(f32, [f32; 4])> = (0..MAX_STOPS)
        .map(|index| {
            let level = index as f32 / (MAX_STOPS - 1) as f32;
            (level, gray(level))
        })
        .collect();
    let last = 1 << (MAX_STOPS - 1);
    let blob = paint_blob(PAINT_LINEAR, EXTEND_PAD, [0.0; 4], last, &stops);
    let red = [1.0, 0.0, 0.0, 1.0];
    let before_last = (MAX_STOPS - 2) as f32 / (MAX_STOPS - 1) as f32;
    assert_eq!(paint(&blob, [1.0, 0.0], red), red);
    assert_eq!(paint(&blob, [2.0, 0.0], red), red);
    let middle = paint(&blob, [(before_last + 1.0) * 0.5, 0.0], red);
    let expected = [
        (before_last + 1.0) * 0.5,
        before_last * 0.5,
        before_last * 0.5,
        1.0,
    ];
    assert_near(&middle, &expected, 1e-5, "before the masked stop");
    // Every stop may be masked; one stop fewer, and the top bit names none.
    let mut all = blob.clone();
    all[11] = u32::MAX;
    GlyphData::new().push_paint(&all).unwrap();
    let mut fewer = blob[..blob.len() - PAINT_STOP_WORDS].to_vec();
    fewer[0] = fewer[0] & 0xFF | ((MAX_STOPS as u32 - 1) << PAINT_STOPS_SHIFT);
    assert_invalid(
        GlyphData::new().push_paint(&fewer),
        "the color mask names stops that do not exist",
    );
    fewer[11] = last >> 1;
    GlyphData::new().push_paint(&fewer).unwrap();
}
