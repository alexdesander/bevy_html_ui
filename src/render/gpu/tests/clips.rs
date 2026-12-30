//! Clips.

use super::*;

#[test]
fn nested_clips_intersect() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let image = drawing.draw_body(
        "#outer { overflow: hidden; width: 30px; height: 30px } \
         #inner { overflow: hidden; position: relative; left: 10px; top: 10px; width: 40px; height: 40px } \
         #content { width: 100px; height: 100px; background: rgb(0, 128, 0) }",
        "<div id=\"outer\"><div id=\"inner\"><div id=\"content\"></div></div></div>",
    );
    image.assert_all(|x, y| {
        if inside(x, y, [10, 10, 30, 30]) {
            [0, 128, 0, 255]
        } else {
            CLEAR
        }
    });
    drawing.finish();
}

#[test]
fn boxes_images_and_text_are_clipped_to_round_corners() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "#o { overflow: hidden; width: 40px; height: 30px; border-radius: 12px; \
               line-height: 10px; color: blue } p { margin: 0; width: 60px; height: 60px }";
    for (extra, content) in [
        ("p { background: blue }", "<p></p>"),
        ("p { background: linear-gradient(blue, blue) }", "<p></p>"),
        (
            "p { border: 30px solid blue; width: 0; height: 0 }",
            "<p></p>",
        ),
        (
            "p { width: 40px; box-shadow: 0 -60px blue, 0 0 blue inset; margin-top: 60px }",
            "<p></p>",
        ),
        ("", "XXXXXX<br>XXXXXX<br>XXXXXX<br>XXXXXX"),
        // A larger turned clip, and one with square corners.
        (
            "p { background: blue; overflow: hidden; transform: rotate(45deg) scale(3) }",
            "<p></p>",
        ),
        // Generated boxes, one inside the clip and one with a clip of its own.
        (
            "#o::before { content: ''; display: block; height: 60px; background: blue }",
            "",
        ),
        (
            "#o { overflow: visible; border-radius: 0 } \
             #o::before { content: 'XXXXXX\\a XXXXXX\\a XXXXXX\\a XXXXXX'; white-space: pre; display: block; \
             height: 30px; overflow: hidden; border-radius: 12px }",
            "",
        ),
    ] {
        for scale in [1.0, 1.5] {
            let image = drawing.draw_at(
                &format!("{css} {extra}"),
                &format!("<div id=\"o\">{content}</div>"),
                (64.0, 48.0),
                scale,
            );
            let [width, height, radius] = [40.0, 30.0, 12.0].map(|side| side * f64::from(scale));
            for (x, y) in (0..image.height).flat_map(|y| (0..image.width).map(move |x| (x, y))) {
                let covered = sampled(x, y, &|x, y| in_round(x, y, width, height, radius));
                let alpha = f64::from(image.at(x, y)[3]) / 255.0;
                // There are seams between adjacent glyphs.
                let seam = !content.starts_with('<') && covered == 1.0;
                assert!(
                    seam || (alpha - covered).abs() < 0.05,
                    "{extra} {content} at {scale}: {x} {y}: {alpha}, {covered}"
                );
            }
        }
    }
    drawing.finish();
}

/// Whether a point is in a rectangle at the origin with round corners.
fn in_round(x: f64, y: f64, width: f64, height: f64, radius: f64) -> bool {
    let nearest = (
        x.clamp(radius, width - radius),
        y.clamp(radius, height - radius),
    );
    (x - nearest.0).hypot(y - nearest.1) <= radius
}

#[test]
fn text_under_turned_and_nested_clips_is_cut_exactly() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    // Maps a point of the document into the turned box.
    let turned = move |x: f64, y: f64| {
        let (x, y) = (x - 24.0, y - 2.0);
        (x * cos + y * sin, y * cos - x * sin)
    };
    let css = "#o { position: absolute; left: 24px; top: 2px; width: 30px; height: 30px; overflow: hidden; \
               transform: rotate(30deg); transform-origin: 0 0 } \
               p { position: absolute; left: -20px; top: -20px; margin: 0; width: 100px; height: 100px; \
               font-size: 100px; line-height: 100px; color: blue }";
    type Inside<'a> = &'a dyn Fn(f64, f64) -> bool;
    let square: Inside = &|x, y| {
        let (u, v) = turned(x, y);
        (0.0..30.0).contains(&u) && (0.0..30.0).contains(&v)
    };
    let round: Inside = &|x, y| {
        let (u, v) = turned(x, y);
        in_round(u, v, 30.0, 30.0, 10.0)
    };
    let both: Inside = &|x, y| round(x, y) && in_round(x - 10.0, y, 28.0, 26.0, 8.0);
    let back = "p { transform: rotate(-30deg) scale(1.5) }";
    for (extra, inside) in [
        ("", square),
        (back, square),
        ("#o { border-radius: 10px }", round),
        (
            "#o { border-radius: 10px } p { transform: rotate(-30deg) scale(1.5) }",
            round,
        ),
        (
            "#o { border-radius: 10px; left: 14px } \
             #w { position: absolute; left: 10px; top: 0; width: 28px; height: 26px; overflow: hidden; border-radius: 8px }",
            both,
        ),
    ] {
        let image = drawing.draw_body(
            &format!("{css} {extra}"),
            "<div id=\"w\"><div id=\"o\"><p>X</p></div></div>",
        );
        for (x, y) in (0..48).flat_map(|y| (0..64).map(move |x| (x, y))) {
            let covered = sampled(x, y, inside);
            let alpha = f64::from(image.at(x, y)[3]) / 255.0;
            // Where two edges meet, their coverages are multiplied.
            assert!(
                (alpha - covered).abs() < 0.15,
                "{extra}: {x} {y}: {alpha}, {covered}"
            );
        }
    }
    drawing.finish();
}
