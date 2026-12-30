//! Borders.

use super::*;

#[test]
fn each_side_of_a_border_has_its_own_width_and_color() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "div { position: absolute; left: 10px; top: 10px; width: 30px; height: 20px; \
         box-sizing: border-box; border-style: solid; border-width: 1px 2px 3px 4px; \
         border-color: rgb(255, 0, 0) rgb(0, 255, 0) rgb(0, 0, 255) rgb(255, 255, 0) }",
        "<div></div>",
    );
    let (red, green, blue, yellow) = (
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 0, 255],
    );
    // The box is from 10 to 40 by 10 to 30. Each corner is split between two
    // colors.
    let in_corner = |x: u32, y: u32| !(14..38).contains(&x) && !(11..27).contains(&y);
    let wrong = image.wrong(|x, y| {
        if !inside(x, y, [10, 10, 40, 30]) || inside(x, y, [14, 11, 38, 27]) {
            CLEAR
        } else if in_corner(x, y) {
            image.at(x, y)
        } else if y < 11 {
            red
        } else if x >= 38 {
            green
        } else if y >= 27 {
            blue
        } else {
            yellow
        }
    });
    assert!(wrong.is_empty(), "{wrong:?}");
    // Each corner has the color of one of its two sides.
    for (x, y, colors) in [
        (10, 10, [yellow, red]),
        (39, 10, [green, red]),
        (39, 29, [green, blue]),
        (10, 29, [yellow, blue]),
    ] {
        assert!(
            colors.contains(&image.at(x, y)),
            "{x} {y} {:?}",
            image.at(x, y)
        );
    }
    drawing.finish();
}

#[test]
fn a_border_wider_than_half_its_box_fills_the_box_in_the_colors_of_its_sides() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let (red, green, blue, yellow) = (
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 0, 255],
    );
    let mut border = drawing.white_quad([4.0, 4.0, 24.0, 14.0]);
    border.flags = QuadInstance::BORDER;
    // The top and the bottom overlap, and so do the left and the right. The
    // inner rectangle is inverted in both directions.
    let data = border_words(
        [6.0, 11.0, 6.0, 11.0],
        [red, green, blue, yellow].map(|color| color.map(|byte| f32::from(byte) / 255.0)),
    );
    let image = drawing.draw_quads_with((28, 18), vec![border], Vec::new(), data);
    image.assert_all(|x, y| {
        if !inside(x, y, [4, 4, 24, 14]) {
            CLEAR
        } else if [red, green, blue, yellow].contains(&image.at(x, y)) {
            image.at(x, y)
        } else {
            [0; 4]
        }
    });
    for (x, y, color) in [(12, 4, red), (23, 9, green), (12, 13, blue), (4, 9, yellow)] {
        assert_eq!(image.at(x, y), color, "{x} {y}");
    }
    drawing.finish();
}

#[test]
fn a_border_with_sides_of_no_width_covers_exactly_the_pixels_of_the_others() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "div { position: absolute; left: 10px; top: 10px; width: 30px; height: 20px; \
         box-sizing: border-box; border-left: 3px solid rgb(255, 255, 0); \
         border-bottom: 2px solid rgb(0, 0, 255) }",
        "<div></div>",
    );
    let (yellow, blue) = ([255, 255, 0, 255], [0, 0, 255, 255]);
    let wrong = image.wrong(|x, y| {
        let (left, bottom) = ((10..13).contains(&x), (28..30).contains(&y));
        if !inside(x, y, [10, 10, 40, 30]) || !(left || bottom) {
            CLEAR
        } else if left && bottom {
            if [yellow, blue].contains(&image.at(x, y)) {
                image.at(x, y)
            } else {
                yellow
            }
        } else if left {
            yellow
        } else {
            blue
        }
    });
    assert!(wrong.is_empty(), "{wrong:?}");
    drawing.finish();
}

#[test]
fn a_border_thicker_than_its_radius_has_square_inner_corners() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "div { position: absolute; left: 10px; top: 6px; width: 40px; height: 30px; \
         box-sizing: border-box; border: solid white; border-width: 6px 2px 7px 3px; \
         border-radius: 4px }",
        "<div></div>",
    );
    // The left and the right side leave 1px and 2px of the horizontal radius.
    // The top and the bottom leave nothing of the vertical one. So the inner
    // corners are square.
    assert_shape(&image, "border", |x, y| {
        in_rounded(x, y, [10.0, 6.0, 50.0, 36.0], [(4.0, 4.0); 4])
            && !((13.0..=48.0).contains(&x) && (12.0..=29.0).contains(&y))
    });
    drawing.finish();
}
