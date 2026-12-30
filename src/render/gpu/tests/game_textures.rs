//! Textures that a game provides.

use super::*;

#[test]
fn a_game_texture_shows_its_colors_in_every_encoding_and_alpha_form_clamped() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let css = "div { height: 4px; background: url(t) } img { display: block } \
               #hard { image-rendering: pixelated }";
    let body = "<div></div><div id=\"hard\"></div><img src=\"t\" width=\"8\" height=\"4\">\
                <img src=\"t\" id=\"hard\" width=\"8\" height=\"4\">";
    for (what, format, texel, encoding, premultiplied, expected) in texture_cases() {
        let texels = texel.repeat(4);
        let texture = drawing.game_texture(format, (2, 2), 1, &texels, encoding, premultiplied);
        let mut wrong = drawing
            .draw_showing(&texture, css, body, (8.0, 16.0))
            .wrong(|_, _| expected);
        wrong.retain(|(.., color)| !near(*color, expected, 1));
        assert!(wrong.is_empty(), "{what}: {wrong:?}");
    }
    drawing.finish();
}

/// A texture of one color, and how a document shows it: a name, the format,
/// the bytes of a texel, the encoding, whether the color is premultiplied, and
/// the color in the document.
type TextureCase = (
    &'static str,
    TextureFormat,
    Vec<u8>,
    UiTextureEncoding,
    bool,
    [u8; 4],
);

fn texture_cases() -> [TextureCase; 13] {
    // A linear 0.5 is 188 encoded, and an encoded 128 is 55 linear.
    let floats = |values: [u16; 4]| values.iter().flat_map(|v| v.to_le_bytes()).collect();
    let bytes = |values: [u8; 4]| Vec::from(values);
    let (unorm, srgb) = (TextureFormat::Rgba8Unorm, TextureFormat::Rgba8UnormSrgb);
    let half_float = TextureFormat::Rgba16Float;
    [
        (
            "opaque srgb",
            unorm,
            bytes([200, 100, 50, 255]),
            Srgb,
            true,
            [200, 100, 50, 255],
        ),
        (
            "srgb premultiplied",
            unorm,
            bytes([100, 50, 25, 128]),
            Srgb,
            true,
            [100, 50, 25, 128],
        ),
        (
            "srgb straight",
            unorm,
            bytes([200, 100, 50, 128]),
            Srgb,
            false,
            [100, 50, 25, 128],
        ),
        (
            "opaque linear",
            unorm,
            bytes([128, 55, 255, 255]),
            Linear,
            true,
            [188, 128, 255, 255],
        ),
        // The straight red is 64 / 128. That is 188 encoded, and half of it is
        // 94.
        (
            "linear premultiplied",
            unorm,
            bytes([64, 0, 128, 128]),
            Linear,
            true,
            [94, 0, 128, 128],
        ),
        (
            "linear straight",
            unorm,
            bytes([128, 0, 255, 128]),
            Linear,
            false,
            [94, 0, 128, 128],
        ),
        // The GPU decodes an sRGB format.
        (
            "srgb format",
            srgb,
            bytes([200, 100, 50, 255]),
            Linear,
            true,
            [200, 100, 50, 255],
        ),
        (
            "srgb format straight",
            srgb,
            bytes([200, 100, 50, 128]),
            Linear,
            false,
            [100, 50, 25, 128],
        ),
        // The 16-bit floats 0.5, 4, -1 and 1. In the next case, a NaN, an
        // infinity, 0 and 2.
        (
            "clamped",
            half_float,
            floats([0x3800, 0x4400, 0xbc00, 0x3c00]),
            Linear,
            true,
            [188, 255, 0, 255],
        ),
        (
            "no numbers",
            half_float,
            floats([0x7e00, 0x7c00, 0, 0x4000]),
            Srgb,
            false,
            [0, 255, 0, 255],
        ),
        (
            "more than its alpha",
            half_float,
            floats([0x3c00, 0x3800, 0, 0x3800]),
            Srgb,
            true,
            [128, 128, 0, 128],
        ),
        (
            "transparent",
            half_float,
            floats([0x3c00, 0x3c00, 0x3c00, 0]),
            Linear,
            true,
            [0; 4],
        ),
        (
            "one channel",
            TextureFormat::R8Unorm,
            vec![200],
            Srgb,
            true,
            [200, 0, 0, 255],
        ),
    ]
}

#[test]
fn a_game_texture_is_smoothed_between_the_colors_that_documents_show() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut row = |texels: [[u8; 4]; 2], encoding, premultiplied| {
        let format = TextureFormat::Rgba8Unorm;
        let texels = texels.as_flattened();
        let texture = drawing.game_texture(format, (2, 1), 1, texels, encoding, premultiplied);
        let css = "img { display: block; width: 8px; height: 2px }";
        let image = drawing.draw_showing(&texture, css, "<img src=t>", (8.0, 2.0));
        [0, 1, 2, 3, 4, 5, 6, 7].map(|x| image.at(x, 0))
    };
    // White that fades into a transparent black stays white.
    let faded = row([WHITE, CLEAR], Srgb, false);
    // Linear colors are mixed as encoded ones.
    let mixed = row([[0, 0, 0, 255], WHITE], Linear, true);
    // The share of the second texel at each pixel.
    let shares = [0.0_f32, 0.0, 0.125, 0.375, 0.625, 0.875, 1.0, 1.0];
    for (x, share) in shares.into_iter().enumerate() {
        let level = |share: f32| (255.0 * share).round() as u8;
        let (first, second) = (level(1.0 - share), level(share));
        assert!(near(faded[x], [first; 4], 1), "{x}: {:?}", faded[x]);
        let expected = [second, second, second, 255];
        assert!(near(mixed[x], expected, 1), "{x}: {:?}", mixed[x]);
    }
    drawing.finish();
}

#[test]
fn a_game_texture_is_drawn_as_an_image_file_of_the_same_pixels_in_every_place() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut scenes = Vec::new();
    for placing in [
        "2px 1px no-repeat",
        "2px 1px",
        "1.5px 0.25px / 21px 13px no-repeat",
        "1.5px 0.25px / 21px 13px",
        "3px 0 / 11px 9px repeat-x",
        "0 0 / 4px 2px",
        "0 0 / 3px 1.5px no-repeat",
        "0 0 / 11px 5px space",
    ] {
        for rendering in ["auto", "pixelated"] {
            scenes.push((
                format!(
                    "div {{ width: 40px; height: 24px; background: url(t) {placing}; \
                     image-rendering: {rendering} }}"
                ),
                "<div></div>",
            ));
        }
    }
    // An image, a background and a border image, in groups and under turned
    // clips.
    let css = "section { position: absolute; left: 10px; top: 6px; width: 40px; height: 36px; overflow: hidden; \
        border-radius: 12px; opacity: 0.6; transform: rotate(20deg); background: rgb(200, 200, 255); color: rgb(120, 0, 0) } \
        section::before { content: \"\"; position: absolute; right: 0; width: 16px; height: 16px; opacity: 0.5; \
        background: url(t) 3px 2px / 8px } \
        section::after { content: \"xx\"; position: absolute; bottom: 2px; transform: scale(1.5) } \
        img { border-radius: 5px; opacity: 0.8 } \
        p { margin: 0; position: absolute; left: 6px; top: 14px; width: 12px; height: 6px; border: 4px solid; \
        border-image: url(t) 4 fill round; box-shadow: 2px 2px 3px black, inset 0 0 2px red }";
    scenes.push((css.into(), "<section><img src=t>x<p></p></section>"));
    // An odd size, whose mip levels are not the exact halves.
    let texels: Vec<u8> = (0..16 * 13_u32)
        .flat_map(|at| [(at % 16 * 16) as u8, (at / 16 * 19) as u8, 90, 255])
        .collect();
    let image = UiImage::decode(&png_of(16, 13, &texels), 16).unwrap();
    let file = upload_image(&drawing.device, &drawing.queue, &image);
    // Opaque texels are the same in every form.
    let textures = [
        (TextureFormat::Rgba8UnormSrgb, Linear),
        (TextureFormat::Rgba8Unorm, Srgb),
    ]
    .map(|(format, encoding)| {
        let texels = image.levels.concat();
        drawing.game_texture(format, (16, 13), file.mips, &texels, encoding, false)
    });
    for (css, body) in scenes {
        let expected = drawing.draw_showing(&file, &css, body, (64.0, 48.0));
        assert!(expected.wrong(|_, _| CLEAR).len() > 1, "{css}");
        for texture in &textures {
            let mut wrong = drawing
                .draw_showing(texture, &css, body, (64.0, 48.0))
                .wrong(|x, y| expected.at(x, y));
            // The GPU interpolates with 8 bits, so a channel can be off by 1 or
            // 2.
            wrong.retain(|&(x, y, color)| !near(color, expected.at(x, y), 2));
            let wrong: Vec<_> = wrong
                .into_iter()
                .map(|(x, y, color)| (x, y, color, expected.at(x, y)))
                .collect();
            assert!(wrong.is_empty(), "{css}: {wrong:?}");
        }
    }
    drawing.finish();
}
