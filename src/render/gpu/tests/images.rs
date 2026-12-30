//! Image files.

use super::*;

#[test]
fn the_quads_of_one_draw_that_name_different_images_each_show_their_own() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // Narrow boxes, so that quads of different images share groups of pixels.
    let colors: Vec<[u8; 4]> = (0..24_u8)
        .map(|index| [index * 10, 255 - index * 10, index * 5, 255])
        .collect();
    let mut css = String::from("i { position: absolute; top: 0; width: 1px; height: 48px }");
    let mut body = String::new();
    for x in 0..64 {
        let image = x * 7 % 24;
        css.push_str(&format!(
            " #x{x} {{ left: {x}px; background: url({image}.png) }}"
        ));
        body.push_str(&format!("<i id=\"x{x}\"></i>"));
    }
    let mut document = painted_in(&css, &body, (64.0, 48.0), 1.0);
    let used: Vec<crate::UsedImage> = document.images().cloned().collect();
    for image in &used {
        let index: usize = image.source.url.trim_end_matches(".png").parse().unwrap();
        drawing.add_image(&image.source.url, &png_file(2, 2, colors[index]));
        document.set_image(image.id, loaded(2, 2));
    }
    crate::test_support::LayOut::paint(&mut document);
    let encoded = drawing.encode(&document);
    assert_eq!(encoded.batches.len(), 64);
    let image = drawing.draw(&encoded);
    image.assert_all(|x, _| colors[x as usize * 7 % 24]);
    drawing.finish();
}

#[test]
fn an_image_repeated_in_tiles_of_whole_pixels_is_exact_and_its_single_tile_fades_into_nothing_else()
{
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    // Red over green, 2 by 2 pixels.
    let file = png_of(2, 2, [RED, RED, GREEN, GREEN].as_flattened());
    let mut draw = |background: &str| {
        let css = format!(
            "body {{ margin: 0 }} div {{ width: 20px; height: 20px; background: {background} }}"
        );
        let mut document = painted_in(&css, "<div></div>", (24.0, 24.0), 1.0);
        let image = document.images().next().unwrap().clone();
        drawing.add_image(&image.source.url, &file);
        document.set_image(image.id, loaded(2, 2));
        crate::test_support::LayOut::paint(&mut document);
        let encoded = drawing.encode(&document);
        drawing.draw(&encoded)
    };
    let in_box = |x, y| inside(x, y, [0, 0, 20, 20]);
    draw("url(a.png)").assert_all(|x, y| match y % 2 {
        _ if !in_box(x, y) => CLEAR,
        0 => RED,
        _ => GREEN,
    });
    // The image is drawn ten times as large. Its first and last quarter have
    // one color.
    let large = draw("url(a.png) 0 0 / 20px");
    for x in 0..20 {
        assert_eq!([large.at(x, 0), large.at(x, 19)], [RED, GREEN], "{x}");
        let middle = large.at(x, 10);
        assert!(middle[0] > 80 && middle[1] > 80, "{middle:?}");
    }
    // When it repeats, each tile is smoothed into the next one.
    let seam = draw("url(a.png) 0 10px / 20px").at(5, 10);
    assert!(seam[0] > 80 && seam[1] > 80, "{seam:?}");
    // There is no smoothing with hard edges or with gaps.
    let div = "url(a.png) 0 5px / 10px";
    let image = draw(&format!("{div}; image-rendering: pixelated"));
    image.assert_all(|x, y| match (y + 5) % 10 {
        _ if !in_box(x, y) => CLEAR,
        0..5 => RED,
        _ => GREEN,
    });
    drawing.finish();
}

#[test]
fn an_image_too_large_for_a_new_device_shows_a_smaller_mip_at_its_own_size() {
    let Some(mut drawing) = Drawing::with_limit(Some(1024)) else {
        return;
    };
    let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    let texels: Vec<u8> = (0..4 * 4096)
        .flat_map(|at| if at % 4096 < 32 { red } else { blue })
        .collect();
    let image = UiImage::decode(&png_of(4096, 4, &texels), 4096).unwrap();
    let mut binding = None;
    let logged = warnings(|| {
        binding = Some(upload_image(&drawing.device, &drawing.queue, &image));
    });
    assert_eq!(logged, 1);
    let binding = binding.unwrap();
    assert_eq!(binding.view.texture().width(), 1024);
    // The image in its own size, and in the slices of a border.
    for css in [
        "div { width: 64px; height: 4px; background: url(t) no-repeat }",
        "div { width: 0; height: 4px; border: solid; border-width: 0 32px; border-image: url(t) 0 64 }",
    ] {
        let shown = drawing.draw_showing(&binding, css, "<div></div>", (64.0, 4.0));
        let left = if css.contains("border") { 16 } else { 32 };
        let wrong = shown.wrong(|x, _| if x < left { red } else { blue });
        // One texel is four pixels of the image.
        let wrong = wrong.iter().find(|(x, ..)| x.abs_diff(left) > 4);
        assert_eq!(wrong, None, "{css}");
    }
    drawing.finish();
}

#[test]
fn a_document_drawn_again_shows_the_images_it_is_given_then_and_all_else_without_them() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut document = painted_in(
        "body { margin: 0 } img, div { display: block; width: 8px; height: 4px } div { background: lime }",
        "<img src=t><div></div>",
        (8.0, 8.0),
        1.0,
    );
    let id = document.images().next().unwrap().id;
    document.set_image(id, loaded(1, 1));
    crate::test_support::LayOut::paint(&mut document);
    let mut encoded = crate::render::encode::encode(&document, &mut drawing.glyphs, true, &Some);
    let mut gpu = DocumentGpu::new(&drawing.device, encoded.size.into());
    drawing.draw_into(&mut gpu, &mut encoded);
    let texture = |texel: &[u8; 4], format, encoding| {
        drawing.game_texture(format, (1, 1), 1, texel, encoding, true)
    };
    let gray = [55, 55, 55, 255];
    let file = texture(&gray, TextureFormat::Rgba8Unorm, Srgb);
    let game = texture(&gray, TextureFormat::Rgba8Unorm, Linear);
    for (image, expected) in [
        (None, CLEAR),
        (Some(&file), gray),
        (Some(&game), [128, 128, 128, 255]),
        (Some(&file), gray),
        (None, CLEAR),
    ] {
        let mut encoder = drawing.device.create_command_encoder(&Default::default());
        gpu.draw(&mut encoder, &drawing.ui, &drawing.groups, &|_| {
            image.cloned()
        });
        drawing.queue.submit([encoder.finish()]);
        let shown = drawing.read(gpu.view().texture());
        assert!(near(shown.at(4, 2), expected, 1), "{:?}", shown.at(4, 2));
        assert_eq!(shown.at(4, 6), [0, 255, 0, 255]);
    }
    drawing.finish();
}
