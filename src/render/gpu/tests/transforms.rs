//! Transformed boxes, text and clips.

use super::*;

#[test]
fn a_document_translated_by_whole_pixels_is_drawn_as_one_moved_by_them() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "div { position: absolute; left: 4.3px; top: 2.6px; width: 30.4px; font: 11px Ahem; \
               background: linear-gradient(red, blue); border: 2px solid; border-radius: 5px } \
               u { background: lime } p { margin: 1.5px; overflow: hidden; height: 8.2px }";
    let body = "<div><p>X <u>XX</u></p></div>";
    let moved = drawing.draw_body(&format!("{css} div {{ margin: 5px 0 0 7px }}"), body);
    let translated = drawing.draw_body(
        &format!("{css} div {{ transform: translate(7px, 5px) }}"),
        body,
    );
    assert_eq!(translated, moved);
    // Two transforms, one inside the other.
    let twice = drawing.draw_body(
        &format!(
            "{css} section {{ transform: translate(3px, 5px) }} div {{ transform: translate(4px) }}"
        ),
        &format!("<section>{body}</section>"),
    );
    assert_eq!(twice, moved);
    drawing.finish();
}

#[test]
fn text_is_scaled_and_turned_with_its_box() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "p { margin: 0; line-height: 10px; width: 10px; height: 10px; color: red; \
               transform-origin: 0 0 }";
    let mut draw = |transform: &str| {
        drawing.draw_body(&format!("{css} p {{ transform: {transform} }}"), "<p>X</p>")
    };
    // Ahem's X is the whole em square.
    for (transform, corners) in [
        ("scale(3, 2)", [0, 0, 30, 20]),
        (
            "translate(30px, 5px) rotate(90deg) scale(2)",
            [10, 5, 30, 25],
        ),
    ] {
        let image = draw(transform);
        image.assert_all(|x, y| {
            if inside(x, y, corners) {
                [255, 0, 0, 255]
            } else {
                CLEAR
            }
        });
    }
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    let image = draw("translate(20px, 3px) rotate(30deg) scale(2)");
    for (x, y) in (0..48).flat_map(|y| (0..64).map(move |x| (x, y))) {
        let covered = sampled(x, y, &|x, y| {
            let (x, y) = (x - 20.0, y - 3.0);
            let (u, v) = (x * cos + y * sin, y * cos - x * sin);
            (0.0..20.0).contains(&u) && (0.0..20.0).contains(&v)
        });
        let alpha = f64::from(image.at(x, y)[3]) / 255.0;
        // The text shader only estimates the coverage of a slanted edge.
        assert!((alpha - covered).abs() < 0.2, "{x} {y}: {alpha}, {covered}");
    }
    drop(draw);
    drawing.finish();
}

#[test]
fn turned_and_skewed_shapes_cover_what_their_area_covers() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "div { position: absolute; left: 12px; top: 10px; width: 36px; height: 24px; \
               box-sizing: border-box; transform-origin: 0 0 }";
    let (sin, cos) = 20_f64.to_radians().sin_cos();
    // Maps a point of the document into the box.
    let turned = |x: f64, y: f64| {
        let (x, y) = (x - 12.0, y - 10.0);
        (x * cos + y * sin, y * cos - x * sin)
    };
    let skewed = |x: f64, y: f64| (x - 12.0 - (y - 10.0) * 0.5, y - 10.0);
    let within = |u: f64, v: f64, margin: f64| {
        (margin..36.0 - margin).contains(&u) && (margin..24.0 - margin).contains(&v)
    };
    let round = |u: f64, v: f64| {
        let nearest = (u.clamp(8.0, 28.0), v.clamp(8.0, 16.0));
        (u - nearest.0).hypot(v - nearest.1) <= 8.0
    };
    type Inside<'a> = &'a dyn Fn(f64, f64) -> bool;
    let cases: [(&str, Inside); 4] = [
        ("background: lime; transform: rotate(20deg)", &|x, y| {
            let (u, v) = turned(x, y);
            within(u, v, 0.0)
        }),
        (
            "background: lime; transform: matrix(1, 0, 0.5, 1, 0, 0)",
            &|x, y| {
                let (u, v) = skewed(x, y);
                within(u, v, 0.0)
            },
        ),
        (
            "background: lime; border-radius: 8px; transform: rotate(20deg)",
            &|x, y| {
                let (u, v) = turned(x, y);
                round(u, v)
            },
        ),
        (
            "border: 3px solid lime; transform: rotate(20deg)",
            &|x, y| {
                let (u, v) = turned(x, y);
                within(u, v, 0.0) && !within(u, v, 3.0)
            },
        ),
    ];
    for (style, inside) in cases {
        let image = drawing.draw_body(&format!("{css} div {{ {style} }}"), "<div></div>");
        for (x, y) in (0..48).flat_map(|y| (0..64).map(move |x| (x, y))) {
            let covered = sampled(x, y, inside);
            let alpha = f64::from(image.at(x, y)[3]) / 255.0;
            let off = (alpha - covered).abs();
            // At a corner, the coverages of the two sides are multiplied.
            assert!(off < 0.12, "{style}: {x} {y}: {alpha}, {covered}");
        }
    }
    drawing.finish();
}

#[test]
fn a_clip_is_turned_with_its_box_and_is_inside_those_around_it() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "#o { overflow: hidden; width: 40px; height: 30px } \
               #i { overflow: hidden; width: 20px; height: 20px; transform: rotate(45deg); \
               transform-origin: 0 0; margin-left: 30px; line-height: 10px; color: blue } \
               p { margin: 0; width: 60px; height: 60px }";
    let body = |content: &str| format!("<div id=\"o\"><div id=\"i\">{content}</div></div>");
    for (extra, content) in [
        ("p { background: blue }", "<p></p>"),
        ("", "XXXXXXXX<br>XXXXXXXX<br>XXXXXXXX"),
        // Content with a transform of its own.
        ("p { background: blue; transform: scale(4) }", "<p></p>"),
    ] {
        let image = drawing.draw_body(&format!("{css} {extra}"), &body(content));
        let half = std::f64::consts::FRAC_1_SQRT_2;
        for (x, y) in (0..48).flat_map(|y| (0..64).map(move |x| (x, y))) {
            let covered = sampled(x, y, &|x, y| {
                let (dx, dy) = (x - 30.0, y);
                let (u, v) = ((dx + dy) * half, (dy - dx) * half);
                (0.0..20.0).contains(&u) && (0.0..20.0).contains(&v) && x < 40.0 && y < 30.0
            });
            let alpha = f64::from(image.at(x, y)[3]) / 255.0;
            // There are seams between adjacent glyphs.
            let whole = covered == 1.0 && content.starts_with('<');
            if covered == 0.0 || whole {
                assert!(
                    (alpha - covered).abs() < 0.02,
                    "{content}: {x} {y}: {alpha}, {covered}"
                );
            }
        }
    }
    drawing.finish();
}

#[test]
fn a_transform_without_an_area_draws_nothing() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    for transform in [
        "scale(0)",
        "scaleX(0)",
        "matrix(1, 1, 1, 1, 0, 0)",
        "scale(1e38) scale(1e38)",
        "scale(1e-30)",
        "translate(1e30px) scale(1e30)",
        "skew(90deg)",
    ] {
        let image = drawing.draw_body(
            &format!(
                "div {{ transform: {transform}; background: red; border: 1px solid; overflow: hidden }} \
                 p {{ background: linear-gradient(red, blue); transform: rotate(3deg) }}"
            ),
            "<div>X<p>X</p></div>",
        );
        image.assert_all(|_, _| CLEAR);
    }
    drawing.finish();
}
