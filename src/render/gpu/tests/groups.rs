//! Groups that fade.

use super::*;

#[test]
fn a_group_fades_its_text_as_one_picture_also_under_a_clip_and_a_transform() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let body = "<p></p><div><span>xx</span> <i>xx</i></div>";
    let css = "p { margin: 0; height: 7px } \
               div { margin-left: 5px; width: 33px; height: 18px; overflow: hidden; background: rgb(0, 0, 200) } \
               span { color: rgb(200, 0, 0); letter-spacing: -5px } \
               i { position: relative; left: -9px; top: 4px; color: rgb(0, 200, 0) } ";
    for extra in [
        "",
        "div { transform: translate(8px, 9px) }",
        "div { transform: rotate(20deg) }",
    ] {
        let solid = drawing.draw_body(&format!("{css} {extra}"), body);
        let faded = drawing.draw_body(&format!("{css} {extra} div {{ opacity: 0.4 }}"), body);
        assert!(solid.texels.contains(&200));
        let wrong = solid
            .texels
            .iter()
            .zip(&faded.texels)
            .filter(|(solid, faded)| (f32::from(**solid) * 0.4 - f32::from(**faded)).abs() > 1.5);
        assert_eq!(wrong.count(), 0, "{extra}");
    }
    drawing.finish();
}

#[test]
fn text_in_groups_is_cut_by_the_round_clips_around_and_inside_them() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // Two groups, so that one is not where the texture begins.
    let body =
        "<section><div>xxxx<br>xxxx</div></section><section><div>xxxx<br>xxxx</div></section>";
    let css = "section { position: absolute; left: 3px; top: 5px; width: 24px; height: 18px } \
               section + section { left: 34px; top: 21px } \
               div { margin: 1px 0 0 2px; width: 30px; line-height: 10px; background: rgb(0, 0, 200); color: rgb(200, 0, 0) } ";
    let round = "overflow: hidden; border-radius: 9px 4px / 7px 9px";
    for extra in [
        format!("section {{ {round} }}"),
        format!("div {{ {round}; width: 22px; height: 16px }}"),
        format!("section, div {{ {round} }} div {{ height: 20px }}"),
        format!("section {{ {round}; transform: rotate(25deg) }}"),
        format!("section {{ {round} }} div {{ transform: rotate(-20deg) scale(1.2) }}"),
        format!("section {{ {round} }} div {{ {round}; transform: rotate(30deg) }}"),
    ] {
        let solid = drawing.draw_body(&format!("{css} {extra}"), body);
        let square = format!("{css} {extra} section, div {{ border-radius: 0 }}");
        assert!(drawing.draw_body(&square, body) != solid, "{extra}");
        assert!(solid.texels.contains(&200), "{extra}");
        let faded = drawing.draw_body(&format!("{css} {extra} div {{ opacity: 0.4 }}"), body);
        let most = solid
            .texels
            .iter()
            .zip(&faded.texels)
            .map(|(solid, faded)| (f32::from(*solid) * 0.4 - f32::from(*faded)).abs())
            .fold(0.0, f32::max);
        assert!(most <= 1.5, "{extra}: {most}");
    }
    drawing.finish();
}

#[test]
fn groups_hold_the_tips_of_turned_and_skewed_clips_and_boxes() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "section { position: absolute; left: 24px; top: 18px; width: 14px; height: 14px } \
               div { position: absolute; left: -60px; top: -60px; width: 200px; height: 200px; background: blue; \
               border: 1px solid blue }";
    let body = "<section><div></div></section>";
    for transform in [
        "rotate(45deg)",
        "rotate(20deg)",
        "skewX(60deg)",
        "skewX(75deg)",
        "rotate(30deg) skewY(70deg)",
        "rotate(90deg)",
    ] {
        for offset in ["", "translate(0.3px, 0.6px)", "translate(0.5px, 0.5px)"] {
            for shape in [
                "section { overflow: hidden",
                "div { left: 0; top: 0; width: 14px; height: 14px",
            ] {
                let css = format!("{css} {shape}; transform: {offset} {transform} }}");
                let plain = drawing.draw_body(&css, body);
                let css = format!("{css} div {{ opacity: 0.99999994 }}");
                let drawn = drawing.draw_body(&css, body);
                let most = plain
                    .texels
                    .iter()
                    .zip(&drawn.texels)
                    .map(|(a, b)| a.abs_diff(*b))
                    .max();
                assert!(most <= Some(2), "{shape} {offset} {transform}: {most:?}");
            }
        }
    }
    drawing.finish();
}

#[test]
fn groups_show_the_same_whether_they_fit_into_one_texture_or_not() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // Each group has two boxes. The third box and its group overlap the first
    // group.
    let css = "div { position: absolute; width: 40px; height: 30px; background: rgb(200, 0, 0) } \
               b { position: absolute; left: 10px; top: 5px; width: 40px; height: 10px; background: rgb(0, 200, 0) } \
               .g { opacity: 0.5 } #b { left: 12px; top: 10px } #c { left: 5px; top: 18px; opacity: 0.75 }";
    let body = "<div class=\"g\"><b></b></div><div class=\"g\" id=\"b\"><b class=\"g\"></b><b></b></div>\
                <div class=\"g\" id=\"c\"><b></b></div>";
    let small = drawing.draw_at(css, body, (64.0, 48.0), 1.0);
    let large = drawing.draw_at(css, body, (200.0, 100.0), 1.0);
    small.assert_all(|x, y| large.at(x, y));
    // The last group overlaps all the others.
    let [red, green, _, alpha] = small.at(8, 46);
    assert!(
        red.abs_diff(150) <= 1 && green == 0 && alpha.abs_diff(191) <= 1,
        "{red} {alpha}"
    );
    drawing.finish();
}

#[test]
fn groups_past_the_limits_fade_what_they_hold_one_by_one() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // Eight nested pictures, and in them a group of two overlapping boxes.
    let body = format!(
        "{}<div id=\"deep\"><b></b><b></b></div>{}",
        "<div><u></u>".repeat(8),
        "</div>".repeat(8)
    );
    let image = drawing.draw_body(
        "div { opacity: 0.9 } #deep { opacity: 0.5 } b, u { position: absolute; background: white } \
         b { width: 4px; height: 4px } u { left: 20px; width: 1px; height: 1px }",
        &body,
    );
    let expected = 255.0 * 0.9_f32.powi(8) * 0.75;
    let alpha = f32::from(image.at(1, 1)[3]);
    assert!((alpha - expected).abs() <= 4.0, "{alpha} {expected}");
    assert_eq!(image.at(5, 5), CLEAR);
    drawing.finish();
}

#[test]
fn color_glyphs_fade_by_themselves_past_the_limits_of_groups() {
    use std::sync::Arc;

    use parley::fontique::Blob;

    use crate::{
        Viewport,
        test_support::{TestFonts, new_document},
    };
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut fonts = TestFonts::ahem();
    let font = Blob::new(Arc::new(font_test_data::COLRV0V1));
    let families = fonts.fonts.collection.register_fonts(font, None);
    let family = fonts.fonts.collection.family_name(families[0].0).unwrap();
    let family = family.to_owned();
    // Color glyphs whose gradients use the color of the text or not, and a
    // layer in that color.
    for glyph in ['\u{f0500}', '\u{f0b00}', '\u{f0b06}'] {
        let mut draw = |opacity: &str| {
            let css = format!(
                "body {{ margin: 0 }} div {{ opacity: 0.99999994 }} \
                 u {{ position: absolute; left: 200px; width: 1px; height: 1px; background: red }} \
                 p {{ margin: 0; font: 40px \"{family}\"; color: rgba(200, 80, 0, 0.8); opacity: {opacity} }}"
            );
            let body = format!(
                "{}<p>{glyph}</p>{}",
                "<div><u></u>".repeat(8),
                "</div>".repeat(8)
            );
            let viewport = Viewport {
                width: 64.0,
                height: 48.0,
                scale: 1.0,
            };
            let mut document = new_document(&css, &body, viewport);
            document.update(&mut fonts.env());
            assert_eq!(document.display_list().flattened, opacity != "1");
            let encoded = drawing.encode(&document);
            drawing.draw(&encoded)
        };
        let solid = draw("1");
        let faded = draw("0.5");
        let shown = solid.texels.iter().filter(|texel| **texel > 40).count();
        assert!(shown > 200, "{shown}");
        for (solid, faded) in solid.texels.iter().zip(&faded.texels) {
            let expected = f32::from(*solid) * 0.5;
            assert!(
                (expected - f32::from(*faded)).abs() <= 2.0,
                "{glyph:?}: {expected} {faded}"
            );
        }
    }
    drawing.finish();
}

#[test]
fn groups_that_show_all_but_nothing_less_look_as_without_groups() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "div { position: absolute; z-index: 0; font-size: 7px; line-height: 1; color: rgb(60, 0, 120) } ";
    // The largest number below 1.
    let groups = format!("{css} .g {{ opacity: 0.99999994 }}");
    let (mut full, mut beside, mut deepest) = (0, 0, 0);
    for seed in 0..150 {
        let mut random = crate::test_support::Random::new(seed);
        let depth = 1 + random.below(4);
        let body = random_groups(&mut random, depth);
        let size = [(64.0, 48.0), (33.0, 70.0), (120.0, 90.0)][random.below(3)];
        let plain = drawing.draw_at(css, &body, size, 1.0);
        let css = format!("body {{ margin: 0; font: 10px Ahem }} {groups}");
        let document = painted_in(&css, &body, size, 1.0);
        let encoded = drawing.encode(&document);
        full += usize::from(encoded.passes.iter().any(|pass| !pass.clear));
        beside += usize::from(
            encoded
                .passes
                .iter()
                .any(|pass| pass.depth > 0 && pass.segments.len() > 1),
        );
        deepest = deepest.max(encoded.surfaces.len());
        let drawn = drawing.draw(&encoded);
        let most = plain
            .texels
            .iter()
            .zip(&drawn.texels)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        // Each picture adds one rounding.
        assert!(most <= Some(4), "{seed}: {most:?} {body}");
    }
    assert!(
        full > 20 && beside > 20 && deepest > 3,
        "{full} {beside} {deepest}"
    );
    drawing.finish();
}

/// Divs, nested to `depth`, that paint many kinds of things. Some of them are
/// groups.
fn random_groups(random: &mut crate::test_support::Random, depth: usize) -> String {
    let mut body = String::new();
    for _ in 0..1 + random.below(3) {
        let mut style = format!(
            "left: {}px; top: {}px; width: {}px; height: {}px; ",
            random.below(120) as f32 * 0.5 - 20.0,
            random.below(80) as f32 * 0.5 - 15.0,
            random.below(160) as f32 * 0.25 + 2.0,
            random.below(120) as f32 * 0.25 + 2.0,
        );
        for _ in 0..random.below(4) {
            style += random.pick(&[
                "background: rgb(200, 0, 0); ",
                "background: rgb(0, 200, 0); ",
                "background: rgba(0, 0, 200, 0.5); ",
                "background: linear-gradient(red, blue); ",
                "border: 1px solid rgb(0, 100, 100); ",
                "border: 3px solid rgba(90, 0, 0, 0.6); ",
                "border-radius: 5px; ",
                "box-shadow: 1px 2px 3px 1px rgb(0, 0, 90); ",
                "box-shadow: inset 2px 1px 4px rgb(0, 90, 0), -3px 0 rgb(90, 90, 0); ",
                "box-shadow: 0 0 6px black; ",
                "overflow: hidden; ",
                "overflow: hidden; border-radius: 9px; ",
                "overflow: hidden; border-radius: 4px 50% 12px / 20px 3px; ",
                "overflow: hidden; transform: rotate(-15deg); ",
                "overflow: hidden; border-radius: 6px; transform: rotate(40deg) scale(1.2); ",
                "overflow-x: clip; ",
                "transform: rotate(25deg); ",
                "transform: translate(3.3px, -2.6px); ",
                "transform: scale(0.7) skewX(10deg); ",
            ]);
        }
        let class = random.pick(&["g", "g", ""]);
        let text = random.pick(&["", "x", "xx x"]);
        let inner = if depth > 1 {
            random_groups(random, depth - 1)
        } else {
            String::new()
        };
        body += &format!("<div class=\"{class}\" style=\"{style}\">{text}{inner}</div>");
    }
    body
}

#[test]
fn the_textures_of_groups_are_shared_and_go_when_none_as_large_was_needed_for_a_while() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = |size: u32| {
        format!(
            "div {{ width: {size}px; height: {size}px; opacity: 0.5; background: red; \
             box-shadow: inset 0 0 2px blue }}"
        )
    };
    let wait = |drawing: &mut Drawing| {
        for _ in 0..120 {
            drawing.groups.end_frame();
        }
    };
    drawing.draw_body(&css(40), "<div></div>");
    drawing.draw_body(&css(20), "<div></div>");
    assert_eq!(drawing.groups.surfaces(), [Some((40, 40))]);
    wait(&mut drawing);
    assert_eq!(drawing.groups.surfaces(), [Some((40, 40))]);
    // Later frames only had a smaller group.
    drawing.draw_body(&css(20), "<div></div>");
    wait(&mut drawing);
    drawing.draw_body(&css(20), "<div></div>");
    assert_eq!(drawing.groups.surfaces(), [Some((20, 20))]);
    wait(&mut drawing);
    // Later frames had no group at all.
    wait(&mut drawing);
    assert_eq!(drawing.groups.surfaces(), [None]);
    drawing.draw_body(
        "p { opacity: 0.5; background: red; height: 5px }",
        "<p></p>",
    );
    assert_eq!(drawing.groups.surfaces(), [None]);
    drawing.finish();
}
