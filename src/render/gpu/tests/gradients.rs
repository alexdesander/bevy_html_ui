//! Gradients and their tiles.

use super::*;

#[test]
fn a_gradient_to_transparent_fades_without_turning_gray() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "div { width: 64px; height: 48px; background: linear-gradient(90deg, red, transparent) }",
        "<div></div>",
    );
    for x in 0..64 {
        let expected = 255.0 * (1.0 - (x as f32 + 0.5) / 64.0);
        let [red, green, blue, alpha] = image.at(x, 20);
        assert!((f32::from(alpha) - expected).abs() <= 1.0, "{x}: {alpha}");
        // Premultiplied red all the way.
        assert!(red.abs_diff(alpha) <= 1 && green == 0 && blue == 0, "{x}");
    }
    drawing.finish();
}

#[test]
fn whole_tiles_repeat_exactly_with_gaps_and_offsets_in_one_quad() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    let css =
        |background: &str| format!("div {{ width: 64px; height: 48px; background: {background} }}");
    let tile = "linear-gradient(90deg, red 3px, blue 3px)";
    let image = drawing.draw_body(&css(&format!("{tile} 2px 0 / 8px 100%")), "<div></div>");
    image.assert_all(|x, _| if (x + 6) % 8 < 3 { red } else { blue });
    // Two tiles in each direction, with gaps of 20 and 8 pixels.
    let image = drawing.draw_body(
        &css(&format!("{tile} 0 0 / 22px 20px space")),
        "<div></div>",
    );
    image.assert_all(|x, y| match (x % 42, y % 28) {
        (0..3, 0..20) => red,
        (3..22, 0..20) => blue,
        _ => CLEAR,
    });
    let image = drawing.draw_body(
        &css(&format!("{tile} 5px 7px / 10px 8px repeat-y")),
        "<div></div>",
    );
    image.assert_all(|x, _| match x {
        5..8 => red,
        8..15 => blue,
        _ => CLEAR,
    });
    drawing.finish();
}

#[test]
fn tiles_finer_than_a_pixel_are_their_average_and_those_without_size_nothing() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut draw = |size: &str, repeat: &str| {
        drawing.draw_body(
            &format!(
                "div {{ width: 64px; height: 48px; \
                 background: linear-gradient(90deg, red, blue) 0 0 / {size} {repeat} }}"
            ),
            "<div></div>",
        )
    };
    for size in ["1px 1px", "0.5px 100%", "0.02px 0.02px"] {
        let image = draw(size, "repeat");
        let wrong = image.wrong(|x, y| {
            let [red, green, blue, alpha] = image.at(x, y);
            let purple = red.abs_diff(128) <= 1 && blue.abs_diff(128) <= 1;
            if purple && green == 0 && alpha == 255 {
                image.at(x, y)
            } else {
                [128, 0, 128, 255]
            }
        });
        assert!(wrong.is_empty(), "{size}: {wrong:?}");
    }
    for size in ["1e-30px 1e-30px", "0 10px", "10px 1e-30px"] {
        for repeat in ["repeat", "space", "round", "no-repeat"] {
            draw(size, repeat).assert_all(|_, _| CLEAR);
        }
    }
    drawing.finish();
}

#[test]
fn a_gradient_covers_the_same_pixels_alike_at_the_smallest_and_largest_scale() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // Many colors in one place, tiles with gaps, and an ellipse, in a page of
    // 64 by 48 pixels.
    let mut draw = |scale: f32| {
        let px = |pixels: f32| pixels / scale;
        let stops = vec![format!("lime {}px, yellow {0}px", px(8.0)); 127].join(", ");
        let css = format!(
            "div {{ height: {}px }} \
             #a {{ background: linear-gradient(90deg, red, {stops}, blue {}px) 0 0 / {}px }} \
             #b {{ background: linear-gradient(90deg, red, blue) 0 0 / {}px {}px space }} \
             #c {{ background: radial-gradient({}px {}px at {}px, red, transparent) }}",
            px(16.0),
            px(16.0),
            px(16.0),
            px(22.0),
            px(6.0),
            px(30.0),
            px(7.0),
            px(32.0)
        );
        let body = "<div id=\"a\"></div><div id=\"b\"></div><div id=\"c\"></div>";
        drawing.draw_at(&css, body, (px(64.0), px(48.0)), scale)
    };
    let plain = draw(1.0);
    // The gradients alone, from the start of the first tile to its end.
    assert_eq!(plain.at(7, 0), [16, 239, 0, 255]);
    let [red, green, blue, _] = plain.at(8, 0);
    assert!(
        red > 230 && green > 230 && blue < 25,
        "{:?}",
        plain.at(8, 0)
    );
    assert_eq!(plain.at(8, 0), plain.at(24, 15));
    assert_eq!(plain.at(30, 18), CLEAR);
    assert_eq!(
        plain.at(30, 39),
        [plain.at(30, 39)[3], 0, 0, plain.at(30, 39)[3]]
    );
    for scale in [0.0625, 16.0] {
        let scaled = draw(scale);
        assert_eq!((scaled.width, scaled.height), (64, 48));
        let wrong = scaled.wrong(|x, y| {
            let (a, b) = (plain.at(x, y), scaled.at(x, y));
            let near = a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
            if near { b } else { a }
        });
        assert!(wrong.is_empty(), "{scale}: {wrong:?}");
    }
    drawing.finish();
}
