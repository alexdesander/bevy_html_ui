//! Backgrounds and the canvas.

use super::*;

#[test]
fn the_canvas_takes_the_background_of_html_else_body_and_neither_paints_it_twice() {
    let document = painted(
        "html { background: rgb(1, 2, 3) } body { background: rgb(4, 5, 6); height: 10px }",
        "",
    );
    assert_eq!(
        lines(&document, "fill"),
        [
            "fill html 0 0 800 600 #010203ff",
            "fill body 0 0 800 10 #040506ff"
        ]
    );
    let document = painted("body { background: rgb(4, 5, 6); height: 10px }", "");
    assert_eq!(
        lines(&document, "fill"),
        ["fill body 0 0 800 600 #040506ff"]
    );
    assert_eq!(lines(&painted("", ""), "fill"), Vec::<String>::new());
}

#[test]
fn a_background_layer_is_one_item_however_often_it_repeats_and_a_tile_without_size_none() {
    let items = |background: &str| {
        let document = painted(
            &format!("div {{ width: 100px; height: 50px; background: {background} }}"),
            "<div></div>",
        );
        (
            lines(&document, "fill").len(),
            lines(&document, "image").len(),
        )
    };
    let gradient = "linear-gradient(red, transparent)";
    assert_eq!(items(gradient), (0, 1));
    assert_eq!(items(&format!("{gradient} 0 0 / 1px 1px")), (0, 1));
    assert_eq!(items(&format!("{gradient}, {gradient} space, red")), (1, 2));
    for size in ["0", "0 5px", "5px 0", "1e-30px", "1e-30px 1e-30px", "0% 0%"] {
        for repeat in ["repeat", "no-repeat", "space", "round"] {
            let background = format!("{gradient} 0 0 / {size} {repeat} red");
            assert_eq!(items(&background), (1, 0), "{background}");
        }
    }
    assert_eq!(items("linear-gradient(transparent, transparent)"), (0, 0));
    // The image lies outside of the box on either side.
    assert_eq!(items(&format!("{gradient} 100px 0 no-repeat")), (0, 0));
    assert_eq!(items(&format!("{gradient} -100px 0 no-repeat")), (0, 0));
    assert_eq!(items(&format!("{gradient} -99px 0 no-repeat")), (0, 1));
    // Layers that an opaque image hides are not painted.
    assert_eq!(items("linear-gradient(red, blue) blue"), (0, 1));
    assert_eq!(
        items("linear-gradient(red, blue), linear-gradient(red, blue)"),
        (0, 1)
    );
    assert_eq!(items("linear-gradient(red, blue) no-repeat blue"), (1, 1));
    assert_eq!(
        items("linear-gradient(red, blue) content-box, linear-gradient(red, blue) blue"),
        (0, 2)
    );
}

#[test]
fn extreme_background_values_paint_finite_numbers() {
    let values = [
        "0",
        "-1e38px",
        "1e38px",
        "1e38%",
        "-1e38%",
        "1e-38px",
        "calc(1e38% - 1e38px)",
        // Infinite on the way, and what would be no number.
        "calc(1e38px * 1e38)",
        "calc(1e38% * 1e38 - 1e38px * 1e38)",
        "calc((1e38px * 1e38 - 1e38px * 1e38) * 0)",
    ];
    for value in values {
        for other in values {
            let css = format!(
                "div {{ width: 100px; height: 50px; \
                 background: radial-gradient(1e38px 1e-38px at {value} {other}, red {value}, \
                 {other}, blue), linear-gradient(1e38deg, red {value}, {other}, blue {value}); \
                 background-position: {value} {other}; background-repeat: repeat, space }} \
                 span {{ background: inherit; padding: 1e30px }} \
                 .s {{ background-size: {value} {other} }} .r {{ background-repeat: round }}"
            );
            let body = "<div></div><div class=\"s\"><span>x</span></div>\
                        <div class=\"s r\"></div>";
            for scale in [0.0625, 1.0, 2.5, 16.0] {
                let document = painted_at(&css, body, scale);
                for item in &document.display_list().items {
                    let Item::Image {
                        rect,
                        paint,
                        tiling,
                        ..
                    } = item
                    else {
                        continue;
                    };
                    let Rect {
                        x,
                        y,
                        width,
                        height,
                    } = tiling.tile;
                    assert!(width > 0.0 && height > 0.0, "{item:?}");
                    assert!(rect.width > 0.0 && rect.height > 0.0, "{item:?}");
                    let mut numbers = vec![x, y, width, height];
                    numbers.extend([rect.x, rect.y, rect.width, rect.height]);
                    numbers.extend([tiling.spacing.0, tiling.spacing.1]);
                    if let Paint::Gradient(gradient) = paint {
                        let (GradientLine::Linear { start: a, end: b }
                        | GradientLine::Radial {
                            center: a,
                            radii: b,
                        }) = gradient.line;
                        numbers.extend([a, b].as_flattened());
                        numbers.extend(gradient.stops.iter().map(|stop| stop.offset));
                        let offsets = gradient.stops.iter().map(|stop| stop.offset);
                        assert!(offsets.is_sorted(), "{item:?}");
                    }
                    assert!(numbers.iter().all(|number| number.is_finite()), "{item:?}");
                }
            }
        }
    }
}

#[test]
fn the_dump_of_an_image_gives_its_tile_and_the_line_and_colors_it_paints() {
    let document = painted(
        "div { margin-left: 3px; width: 100px; height: 50px; border-radius: 2px; \
         background: linear-gradient(90deg, red -50%, rgba(0, 0, 255, 0.2)) 5px 6px / \
         20px 10px space repeat, radial-gradient(10px 20px at 7px 25%, lime, blue 50%) \
         no-repeat, linear-gradient(red, red) 0 4px / 10px 10px repeat-x } \
         section { overflow: hidden; width: 50px }",
        "<section><div></div></section>",
    );
    let radii = "radii 2 2 2 2 2 2 2 2 clip 0";
    assert_eq!(
        lines(&document, "image"),
        [
            format!(
                "image div 3 0 100 50 tile 3 4 10 10 spacing 0 0 repeat true false \
                 #ff0000ff {radii}"
            ),
            format!(
                "image div 3 0 100 50 tile 3 0 100 50 spacing 0 0 repeat false false \
                 radial 7 12.5 10 20 0 #00ff00ff 0.5 #0000ffff {radii}"
            ),
            format!(
                "image div 3 0 100 50 tile 3 -4 20 10 spacing 0 0 repeat true true \
                 linear 0 5 20 5 -0.5 #ff0000ff 1 #0000ff33 {radii}"
            ),
        ]
    );
}
