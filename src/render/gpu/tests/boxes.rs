//! Fills and shadows.

use super::*;

#[test]
fn a_solid_box_covers_exactly_its_pixels_with_exactly_its_srgb_bytes() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "div { position: absolute; left: 5px; top: 7px; width: 20px; height: 10px; \
         background: rgb(200, 100, 50) }",
        "<div></div>",
    );
    image.assert_all(|x, y| {
        if inside(x, y, [5, 7, 25, 17]) {
            [200, 100, 50, 255]
        } else {
            CLEAR
        }
    });
    drawing.finish();
}

#[test]
fn a_half_transparent_box_over_another_blends_on_encoded_values_as_a_browser_does() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "div { position: absolute; left: 0; top: 0; width: 10px; height: 10px } \
         #under { background: rgb(0, 0, 255) } #over { background: rgba(255, 0, 0, 0.5) }",
        "<div id=\"under\"></div><div id=\"over\"></div>",
    );
    // Alpha 0.5 is the byte 128. The result is red 255 * 128 / 255 over blue
    // 255 * 127 / 255. A blend of linear values would give about 188 of each.
    let [red, green, blue, alpha] = image.at(5, 5);
    assert!(
        red.abs_diff(128) <= 1 && green == 0 && blue.abs_diff(127) <= 1 && alpha == 255,
        "{:?}",
        image.at(5, 5)
    );
    drawing.finish();
}

#[test]
fn rounded_corners_are_within_8_of_255_of_their_area_on_edges_and_exact_elsewhere() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "div { position: absolute; left: 10px; top: 6px; width: 40px; height: 30px; \
               box-sizing: border-box;";
    let rect = [10.0, 6.0, 50.0, 36.0];
    // A circle, an ellipse, a curve that bends within one pixel, and four
    // corners of their own.
    for (radius, radii) in [
        ("12px", [(12.0, 12.0); 4]),
        ("16px / 9px", [(16.0, 9.0); 4]),
        ("1.5px", [(1.5, 1.5); 4]),
        (
            "2px 6px 12px 18px / 3px 9px 5px 14px",
            [(2.0, 3.0), (6.0, 9.0), (12.0, 5.0), (18.0, 14.0)],
        ),
    ] {
        let image = drawing.draw_body(
            &format!("{css} background: white; border-radius: {radius} }}"),
            "<div></div>",
        );
        assert_shape(&image, radius, |x, y| in_rounded(x, y, rect, radii));
    }
    // The inner radii of a border are the outer ones minus the widths of the
    // sides.
    let image = drawing.draw_body(
        &format!(
            "{css} border: solid white; border-width: 1px 3px 6px 2px; border-radius: 10px }}"
        ),
        "<div></div>",
    );
    let inner = [(8.0, 9.0), (7.0, 9.0), (7.0, 4.0), (8.0, 4.0)];
    assert_shape(&image, "border", |x, y| {
        in_rounded(x, y, rect, [(10.0, 10.0); 4])
            && !in_rounded(x, y, [12.0, 7.0, 47.0, 30.0], inner)
    });
    drawing.finish();
}

#[test]
fn a_corner_with_one_zero_radius_is_square() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut wide = drawing.white_quad([2.0, 2.0, 22.0, 12.0]);
    wide.radii_x = [10.0; 4];
    let mut tall = drawing.white_quad([2.0, 14.0, 22.0, 24.0]);
    tall.radii_y = [5.0; 4];
    let image = drawing.draw_quads((24, 26), vec![wide, tall]);
    image.assert_all(|x, y| {
        if inside(x, y, [2, 2, 22, 12]) || inside(x, y, [2, 14, 22, 24]) {
            [255; 4]
        } else {
            CLEAR
        }
    });
    drawing.finish();
}

#[test]
fn a_fill_on_fractional_pixels_covers_each_edge_pixel_by_its_share() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let rect = [2.5, 3.25, 12.5, 8.75];
    let quad = drawing.white_quad(rect);
    let image = drawing.draw_quads((16, 12), vec![quad]);
    let mut wrong = Vec::new();
    for y in 0..image.height {
        for x in 0..image.width {
            let [red, green, blue, alpha] = image.at(x, y);
            let expected = area(x, y, rect) * 255.0;
            if (f32::from(alpha) - expected).abs() > 1.0
                || red != alpha
                || green != alpha
                || blue != alpha
            {
                wrong.push((x, y, image.at(x, y), expected));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    drawing.finish();
}

fn area(x: u32, y: u32, [left, top, right, bottom]: [f32; 4]) -> f32 {
    let (x, y) = (x as f32, y as f32);
    let width = ((x + 1.0).min(right) - x.max(left)).max(0.0);
    let height = ((y + 1.0).min(bottom) - y.max(top)).max(0.0);
    width * height
}

#[test]
fn boxes_partly_or_far_outside_the_texture_draw_only_their_pixels_inside_it() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let quads = vec![
        // Across the top left corner, and from the inside to far past the right
        // edge.
        drawing.white_quad([-5.0, -3.0, 5.0, 4.0]),
        drawing.white_quad([20.0, 10.0, 6.7e7, 12.0]),
        // Across the whole texture, from far outside on both sides. The layout
        // limits lengths to 2^25 pixels, and these are longer.
        drawing.white_quad([-6.7e7, 20.0, 6.7e7, 22.0]),
        // Fully outside, on each side.
        drawing.white_quad([40.0, 0.0, 50.0, 10.0]),
        drawing.white_quad([-20.0, 5.0, -10.0, 15.0]),
        drawing.white_quad([0.0, -20.0, 10.0, -10.0]),
        drawing.white_quad([0.0, 30.0, 10.0, 40.0]),
    ];
    let image = drawing.draw_quads((32, 24), quads);
    image.assert_all(|x, y| {
        if inside(x, y, [0, 0, 5, 4]) || inside(x, y, [20, 10, 32, 12]) || (20..22).contains(&y) {
            [255; 4]
        } else {
            CLEAR
        }
    });
    drawing.finish();
}

#[test]
fn quads_without_area_borders_without_width_and_empty_clips_draw_nothing() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut quads = vec![
        drawing.white_quad([5.0, 5.0, 5.0, 15.0]),
        drawing.white_quad([2.0, 8.0, 14.0, 8.0]),
        drawing.white_quad([12.0, 12.0, 4.0, 4.0]),
    ];
    let clips = vec![[5.0, 5.0, 5.0, 5.0], [10.0, 10.0, 2.0, 2.0]];
    for clip in 0..2 {
        let mut clipped = drawing.white_quad([0.0, 0.0, 16.0, 16.0]);
        clipped.clip = clip;
        quads.push(clipped);
    }
    let mut border = drawing.white_quad([2.0, 2.0, 14.0, 14.0]);
    border.flags = QuadInstance::BORDER;
    quads.push(border);
    let data = border_words([0.0; 4], [[1.0; 4]; 4]);
    let image = drawing.draw_quads_with((16, 16), quads, clips, data);
    image.assert_all(|_, _| CLEAR);
    drawing.finish();
}

#[test]
fn a_shadow_without_a_blur_is_the_fill_of_its_shape_outside_its_box() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = |rest: &str| {
        format!(
            "div {{ position: absolute; width: 20px; height: 16px; border-radius: 7px; {rest} }}"
        )
    };
    let shadow = css("left: 10px; top: 10px; box-shadow: 5px 3px red");
    let fill = css("left: 15px; top: 13px; background: red");
    let mut draw = |css: &str| drawing.draw_at(css, "<div></div>", (40.0, 40.0), 1.0);
    let (shadow, fill) = (draw(&shadow), draw(&fill));
    drawing.finish();
    shadow.assert_all(|x, y| {
        if inside(x, y, [10, 10, 30, 26]) {
            shadow.at(x, y)
        } else {
            fill.at(x, y)
        }
    });
    assert_eq!(shadow.at(20, 18), CLEAR, "under the box");
    assert_eq!(shadow.at(32, 20), [255, 0, 0, 255]);
}
