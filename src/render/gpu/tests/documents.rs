//! Whole documents, drawn once or several in one frame.

use super::*;

#[test]
fn boxes_and_text_draw_in_the_order_of_the_list() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // The text is over the background of its block. A positioned box is over
    // the text.
    let image = drawing.draw_body(
        "#a { background: rgb(255, 0, 0); color: rgb(0, 0, 0) } \
         #b { position: absolute; left: 5px; top: 0; width: 10px; height: 10px; z-index: 1; \
         background: rgb(0, 0, 255) }",
        "<div id=\"a\">XX</div><div id=\"b\"></div>",
    );
    for (x, expected) in [
        (2, [0, 0, 0, 255]),
        (7, [0, 0, 255, 255]),
        (12, [0, 0, 255, 255]),
        (17, [0, 0, 0, 255]),
        (30, [255, 0, 0, 255]),
    ] {
        assert_eq!(image.at(x, 5), expected, "{x}");
    }
    drawing.finish();
}

#[test]
fn a_document_at_scale_2_draws_at_twice_the_size_with_sharp_edges() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "body { color: rgb(10, 20, 30) } #box { position: absolute; left: 5px; top: 20px; \
               width: 20px; height: 7px; background: rgb(200, 100, 50) }";
    let body = "<div>XX X</div><div id=\"box\"></div>";
    let single = drawing.draw_at(css, body, (40.0, 30.0), 1.0);
    let double = drawing.draw_at(css, body, (40.0, 30.0), 2.0);
    assert_eq!((double.width, double.height), (80, 60));
    assert!(
        single
            .texels
            .chunks(4)
            .any(|texel| texel == [10, 20, 30, 255])
    );
    // Each pixel shows one pixel of the document at scale 1.
    double.assert_all(|x, y| single.at(x / 2, y / 2));
    drawing.finish();
}

#[test]
fn every_control_draws_in_the_default_look_with_the_accent_color() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "input, button, select, progress { position: absolute; margin: 0; font: 10px Ahem } \
        #a { left: 0; top: 0 } #b { left: 20px; top: 0 } #c { left: 40px; top: 0 } \
        #d { left: 60px; top: 0; width: 60px; height: 10px } #e { left: 0; top: 20px } \
        #f { left: 0; top: 40px; width: 100px } #g { left: 130px; top: 20px } \
        #h { left: 130px; top: 0; accent-color: rgb(200, 0, 0) } #i { left: 140px; top: 40px; width: 60px }";
    let body = "<input id=a type=checkbox><input id=b type=checkbox checked><input id=c type=radio checked>\
        <progress id=d value=1></progress><button id=e>ab</button><input id=f type=range value=100>\
        <select id=g><option>x</option></select><input id=h type=checkbox checked><input id=i value=v>";
    let image = drawing.draw_at(css, body, (220.0, 60.0), 1.0);
    let accent = [0x4c, 0x8d, 0xff, 255];
    let surface = [0x2b, 0x2d, 0x31, 255];
    // The colors may be off by a rounding error.
    let near = |x: u32, y: u32, expected: [u8; 4]| {
        let found = image.at(x, y);
        let off = found.iter().zip(expected).map(|(a, b)| a.abs_diff(b)).max();
        assert!(off <= Some(2), "{x} {y}: {found:?}, not {expected:?}");
    };
    // In this order: an unchecked box, a checked box, the ring of a radio
    // button, a full progress bar, a button, a checked box with its own accent
    // color, a field, and its text.
    near(3, 6, surface);
    near(22, 6, accent);
    near(46, 0, accent);
    near(90, 5, accent);
    near(3, 25, surface);
    near(132, 6, [200, 0, 0, 255]);
    near(196, 45, surface);
    near(148, 45, [0xe6, 0xe6, 0xe6, 255]);
    drawing.finish();
}

#[test]
fn a_document_with_no_pixels_leaves_its_texture_alone_and_an_empty_one_clears_it() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut gpu = DocumentGpu::new(&drawing.device, (16, 8).into());
    let mut paint = |css: &str, size| {
        let mut encoded = drawing.encode(&painted_in(css, "", size, 1.));
        gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
        let mut encoder = drawing.device.create_command_encoder(&Default::default());
        gpu.draw(&mut encoder, &drawing.ui, &drawing.groups, &|_| None);
        drawing.queue.submit([encoder.finish()]);
        drawing.read(gpu.view().texture())
    };
    let red = paint("html { background: red }", (16., 8.));
    red.assert_all(|_, _| [255, 0, 0, 255]);
    for size in [(0., 8.), (16., 0.), (17., 8.)] {
        assert_eq!(paint("html { background: blue }", size), red);
    }
    paint("", (16., 8.)).assert_all(|_, _| CLEAR);
}

#[test]
fn drawing_the_same_encoded_document_twice_gives_identical_texels() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let document = painted_in(
        "body { margin: 0; font: 10px Ahem } div { border: 2px solid rgba(0, 90, 200, 0.7); \
         border-radius: 7px 3px; background: rgba(255, 200, 0, 0.4); color: rgb(20, 20, 20) }",
        "<div>Xx <u>ab</u></div>",
        (64.0, 48.0),
        1.0,
    );
    let encoded = drawing.encode(&document);
    let first = drawing.draw(&encoded);
    let second = drawing.draw(&encoded);
    assert!(first.texels.iter().any(|&byte| byte != 0));
    assert_eq!(first, second);
    drawing.finish();
}

#[test]
fn two_documents_drawn_in_one_frame_each_fill_their_own_texture() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css =
        "body { margin: 0; font: 10px Ahem } div { background: rgb(0, 128, 0); color: white }";
    let first = drawing.encode(&painted_in(css, "<div>XX</div>", (32.0, 16.0), 1.0));
    let second = drawing.encode(&painted_in(
        &format!("{css} div {{ border: 2px solid red; border-radius: 3px }}"),
        "<div>X</div>",
        (24.0, 20.0),
        1.0,
    ));
    let alone = [drawing.draw(&first), drawing.draw(&second)];
    let mut encoder = drawing.device.create_command_encoder(&Default::default());
    let targets = [first, second].map(|mut encoded| {
        let mut gpu = DocumentGpu::new(&drawing.device, encoded.size.into());
        gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
        gpu.draw(&mut encoder, &drawing.ui, &drawing.groups, &|_| None);
        gpu
    });
    drawing.queue.submit([encoder.finish()]);
    for (gpu, image) in targets.iter().zip(alone) {
        assert_eq!(drawing.read(gpu.view().texture()), image);
    }
}

#[test]
fn documents_with_groups_drawn_in_one_frame_and_with_other_contents_in_the_next_show_their_own() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "body { margin: 0; font: 10px Ahem } div { height: 14px; opacity: 0.5; \
               background: rgb(0, 128, 0); color: white } p { margin: 3px 5px; opacity: 0.5; \
               background: linear-gradient(red, blue) }";
    let bodies = [
        "<div>XX</div>",
        "<div>X<p>X</p></div><p>X</p><div><p>XX</p></div>",
        "<p>XXX</p>",
    ];
    let size = (40.0, 60.0);
    let encoded = bodies.map(|body| drawing.encode(&painted_in(css, body, size, 1.0)));
    let alone = encoded.each_ref().map(|encoded| drawing.draw(encoded));
    assert!(alone[0] != alone[1] && alone[1] != alone[2]);
    let device = drawing.device.clone();
    for encoded in &encoded {
        drawing.groups.reserve(&device, &encoded.surfaces);
    }
    let mut gpus =
        [0; 3].map(|_| DocumentGpu::new(&drawing.device, (size.0 as u32, size.1 as u32).into()));
    // Each frame gives every texture another document, with more or fewer uniforms than before.
    for frame in 0..4 {
        let mut encoder = drawing.device.create_command_encoder(&Default::default());
        for (index, gpu) in gpus.iter_mut().enumerate() {
            let mut encoded = encoded[(index + frame) % 3].clone();
            encoded.mark_all();
            gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
            gpu.draw(&mut encoder, &drawing.ui, &drawing.groups, &|_| None);
        }
        drawing.queue.submit([encoder.finish()]);
        for (index, gpu) in gpus.iter().enumerate() {
            let image = drawing.read(gpu.view().texture());
            assert_eq!(
                image,
                alone[(index + frame) % 3],
                "frame {frame}, texture {index}"
            );
        }
    }
    drawing.finish();
}

#[test]
fn documents_of_hostile_values_of_every_property_draw_without_a_complaint() {
    use crate::test_support::Random;
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    drawing.add_image(&"a.png".into(), &png_file(4, 4, RED));
    drawing.add_image(&"b.png".into(), &png_file(1, 9, GREEN));
    let css = "body { margin: 0; font: 10px Ahem } div { width: 30px; height: 20px } img { object-fit: inherit; width: 1em } \
               .p::before { content: \"x\"; opacity: inherit; transform: inherit; box-shadow: inherit; background: inherit } \
               .p::after { content: \"\"; display: block; height: 5px; border-image: inherit; border: inherit; border-radius: inherit; overflow: hidden } \
               b { opacity: 0.5; transform: inherit; border-radius: inherit; overflow: clip; display: inline-block; width: 9px; height: 9px; background: inherit }";
    let (mut items, mut pictures, mut transforms, mut clips) = (0, 0, 0, 0);
    for seed in 1..=160 {
        let mut random = Random::new(seed);
        // Some documents are as deep as boxes can nest.
        let depth = [1, 2, 4, 5][random.below(4)];
        let mut body = hostile_boxes(&mut random, depth);
        if seed % 8 == 0 {
            let style =
                "overflow: hidden; border-radius: 9px; opacity: 0.9; transform: rotate(3deg)";
            let open = format!("<div class=\"p\" style=\"{style}\">").repeat(70);
            body = format!("{open}{body}{}", "</div>".repeat(70));
        }
        let scale = [0.0625, 0.5, 1.0, 1.5, 2.0, 16.0][random.below(6)];
        let mut document = painted_in(css, &body, (64.0 / scale, 48.0 / scale), scale);
        let used: Vec<_> = document.images().map(|image| image.id).collect();
        for id in used {
            let size = [(4, 4), (1, 9), (u32::MAX, 1), (0, 3)][random.below(4)];
            document.set_image(id, loaded(size.0, size.1));
        }
        let mut fonts = crate::test_support::TestFonts::ahem();
        document.update(&mut fonts.env());
        let list = document.display_list();
        let dump = crate::dump::display_list(&document);
        assert!(
            !dump.contains("NaN") && !dump.contains("inf"),
            "{seed}: {dump}"
        );
        for item in &list.items {
            let map = item
                .transform()
                .map(|index| list.transforms[index as usize]);
            let fits = |map: crate::paint::Transform| map.0.iter().all(|n| n.abs() <= 1e12);
            assert!(map.is_none_or(fits), "{seed}: {map:?}");
        }
        items += list.items.len();
        transforms += list.transforms.len();
        clips += list.clips.len();
        let picture = |item: &&Item| matches!(item, Item::BeginGroup { picture: true, .. });
        pictures += list.items.iter().filter(picture).count();
        let encoded = drawing.encode(&document);
        let numbers = encoded.quads.iter().flat_map(|quad| quad.rect);
        assert!(numbers.into_iter().all(f32::is_finite), "{seed}: {body}");
        let image = drawing.draw(&encoded);
        // Colors are premultiplied, so no channel is larger than the alpha.
        for texel in image.texels.as_chunks::<4>().0 {
            let [red, green, blue, alpha] = *texel;
            assert!(
                red.max(green).max(blue) <= alpha.saturating_add(2),
                "{seed}: {texel:?} {body}"
            );
        }
    }
    assert!(
        items > 500 && pictures > 50 && transforms > 100 && clips > 100,
        "{items} {pictures} {transforms} {clips}"
    );
    drawing.finish();
}

/// Nested boxes with extreme values in every property that affects how a box
/// looks.
fn hostile_boxes(random: &mut crate::test_support::Random, depth: usize) -> String {
    const NUMBERS: [&str; 9] = [
        "0",
        "-1",
        "0.001",
        "1e-38",
        "1e38",
        "-1e38",
        "3",
        "70",
        "calc(1e38 * 1e38)",
    ];
    const IMAGES: [&str; 6] = [
        "url(a.png)",
        "url(b.png)",
        "linear-gradient(45deg, red -1e38px, 1e38px, blue)",
        "radial-gradient(circle 1e-38px at 1e38px, red, blue)",
        "radial-gradient(1e38px 1e-38px at 50% -1e38px, red 1e38%, transparent)",
        "none",
    ];
    let mut body = String::new();
    for _ in 0..1 + random.below(2) {
        let mut style = String::new();
        for _ in 0..1 + random.below(6) {
            let (a, b, c) = (
                random.pick(&NUMBERS),
                random.pick(&NUMBERS),
                random.pick(&NUMBERS),
            );
            let image = random.pick(&IMAGES);
            let repeat = random.pick(&["round", "space", "repeat"]);
            style += &match random.below(14) {
                0 => format!(
                    "box-shadow: calc({a} * 1px) 1px calc({b} * 1px) calc({c} * 1px) red, inset calc({c} * 1px) 2px 3px calc({a} * 1px); "
                ),
                1 => format!(
                    "border: 3px solid; border-image: {image} {a} {b} fill / {c} auto / {b} {repeat}; "
                ),
                2 => format!(
                    "background: {image} calc({a} * 1px) calc({b} * 1%) / calc({c} * 1px) auto {repeat}; "
                ),
                3 => format!(
                    "background: {image} center / calc({a} * 1%) calc({b} * 1px) space {repeat} content-box, {image} lime; "
                ),
                4 => format!("transform: scale({a}, {b}) rotate(calc({c} * 1deg)); "),
                5 => format!(
                    "transform: matrix({a}, {b}, {c}, 1, {b}, {a}); transform-origin: calc({c} * 1px) calc({a} * 1%); "
                ),
                6 => format!(
                    "transform: translate(calc({a} * 1px), calc({b} * 1%)) skew(calc({c} * 1deg), 89.9999deg); "
                ),
                7 => format!(
                    "overflow: hidden; border-radius: calc({a} * 1px) calc({b} * 1%) / calc({c} * 1px); "
                ),
                8 => format!("opacity: {a}; "),
                9 => "opacity: 0.5; ".to_owned(),
                10 => format!("width: calc({a} * 1px); height: calc({b} * 1px); "),
                11 => format!("position: absolute; left: calc({a} * 1px); z-index: 1; "),
                12 => "overflow: hidden; border-radius: 9px; opacity: 0.7; ".to_owned(),
                _ => "transform: rotate(30deg) scale(1.1); ".to_owned(),
            };
        }
        let inner = if depth > 1 {
            hostile_boxes(random, depth - 1)
        } else {
            String::new()
        };
        let fit = random.pick(&["cover", "none", "contain"]);
        let text = random.pick(&[
            "",
            "x",
            "<b></b>",
            "<img src=\"a.png\">",
            "<img src=\"b.png\">",
        ]);
        body +=
            &format!("<div style=\"{style} object-fit: {fit}\" class=\"p\">{text}{inner}</div>");
    }
    body
}
