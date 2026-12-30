//! Documents that both suites draw, and checks of the result.

use std::collections::HashMap;

use skrifa::MetadataProvider;

use super::{
    Renderer, Rgba, compare, decode_png,
    document::{document, font_env},
    pixels,
};
use crate::{
    Fonts,
    render::{encode::Encoded, gpu::DocumentGpu},
};

impl Renderer {
    /// Encodes glyphs of real fonts, each in a cell of its own. First come
    /// outlines of TrueType, CFF and variable fonts, some of them turned, bold
    /// or slanted. Color glyphs with every kind of gradient follow.
    pub(in crate::render) fn encode_glyphs(&mut self) -> Encoded {
        let html = "<!DOCTYPE html><html><head><style>\
                    body{margin:0;font-size:21.4px;color:rgba(200,80,0,.8)}\
                    p{position:absolute;margin:0;line-height:32px;white-space:pre}\
                    .turned{transform:rotate(17deg)}.bold{font-weight:900;font-style:italic}\
                    </style></head><body></body></html>";
        let mut doc = document(html, &HashMap::new(), (512., 512.), 1.);
        let mut fonts = Fonts::default();
        let mut cell = 0;
        for (data, class, count) in [
            (font_test_data::TINOS_SUBSET, "", 32),
            (font_test_data::TINOS_SUBSET, "turned", 16),
            (font_test_data::TINOS_SUBSET, "bold", 16),
            (font_test_data::NOTO_SANS_JP_CFF, "", 16),
            (font_test_data::CANTARELL_VF_TRIMMED, "bold", 16),
            (font_test_data::CANTARELL_VF_TRIMMED, "", 16),
            (font_test_data::COLRV0V1, "", 128),
        ] {
            let family = fonts.load(data).unwrap();
            let mut chars: Vec<u32> = skrifa::FontRef::new(data)
                .unwrap()
                .charmap()
                .mappings()
                .map(|(code, _)| code)
                .filter(|&code| code > 32)
                .collect();
            chars.sort_unstable();
            let step = (chars.len() / count).max(1);
            let chars = chars.into_iter().filter_map(char::from_u32);
            for char in chars.step_by(step).take(count) {
                let dom = doc.dom_mut();
                let text = dom.create_text(&char.to_string()).unwrap();
                let block = dom.create_element("p").unwrap();
                let (x, y) = (cell % 16 * 32 + 4, cell / 16 * 32);
                let style = format!("left:{x}px;top:{y}px;font-family:\"{family}\"");
                dom.set_attribute(block, "style", &style).unwrap();
                dom.set_attribute(block, "class", class).unwrap();
                dom.append_child(block, text).unwrap();
                let body = dom.body().unwrap();
                dom.append_child(body, block).unwrap();
                cell += 1;
            }
        }
        doc.update(&mut font_env(&mut fonts, &mut self.layout));
        self.encode(&doc)
    }

    /// Draws glyphs of many fonts, for [`check_glyphs`].
    pub fn draw_glyphs(&mut self) -> wgpu::Texture {
        let mut encoded = self.encode_glyphs();
        self.draw_encoded(&mut encoded)
    }

    /// Draws a document, and then again after hundreds of lines were patched
    /// into it. The buffers and tables have to grow for that, and keep what
    /// they hold.
    ///
    /// The upper half stays: green text beside a red gradient. In the lower
    /// half all lines are on top of each other, with yellow text. Only the
    /// last line has a blue border on its right.
    pub fn draw_patched(&mut self) -> wgpu::Texture {
        let lines = |count| "x ".repeat(count);
        let html = "<!DOCTYPE html><html><head><style>body{margin:0;font:8px Ahem}\
                    p,b{position:absolute;margin:0;left:0;width:16px}\
                    p{top:0;height:8px;color:lime;background:linear-gradient(red,red)}\
                    b{top:13px;line-height:0;color:yellow}\
                    i{font-style:normal;border:1px solid blue;border-width:1px 8px 1px 0}\
                    </style></head><body><p>x</p><b><i>LINES</i></b></body></html>";
        let html = html.replace("LINES", &lines(100));
        let mut doc = document(&html, &HashMap::new(), (16., 16.), 1.);
        doc.update(&mut self.env());
        let mut encoded = self.encode(&doc);
        let mut gpu = DocumentGpu::new(&self.device, encoded.size.into());
        self.draw_into(&mut gpu, &mut encoded);
        let dom = doc.dom();
        let text = dom
            .descendants(dom.root())
            .filter(|&node| dom.text(node).is_some())
            .last()
            .unwrap();
        doc.dom_mut().set_text(text, &lines(400)).unwrap();
        doc.update(&mut self.env());
        assert!(self.patch(&mut encoded, &doc));
        let changes = encoded.changes();
        for ranges in [&changes.quads, &changes.glyphs, &changes.data] {
            assert!(ranges.0[0].start > 50, "{ranges:?}");
        }
        // The first row of the table holds the red gradient, and is not
        // written again.
        assert!(changes.data.0[0].start >= 1024, "{:?}", changes.data);
        self.draw_into(&mut gpu, &mut encoded);
        gpu.view().texture().clone()
    }
}

/// Checks the pixels of [`Renderer::draw_patched`], as RGBA. Only one pixel
/// inside each of the four parts is certain, because their edges are blended
/// once for every line.
pub fn check_patched(rgba: &[u8]) -> Result<(), String> {
    let texels = rgba.as_chunks::<4>().0;
    for (x, y, expected) in [
        (3, 3, [0, 255, 0, 255]),
        (12, 3, [255, 0, 0, 255]),
        (3, 12, [255, 255, 0, 255]),
        (12, 12, [0, 0, 255, 255]),
    ] {
        let found = texels[y * 16 + x];
        if found != expected {
            return Err(format!("patched at {x} {y}: {found:?}, not {expected:?}"));
        }
    }
    Ok(())
}

/// A PNG file with what [`Renderer::draw_glyphs`] should draw. It comes from
/// the CPU reference of the text shader.
pub const GLYPHS: &[u8] = include_bytes!("../../../tests/ui/glyphs.png");

/// Compares the pixels of [`Renderer::draw_glyphs`], as RGBA, with [`GLYPHS`].
///
/// At most `percent` of them may differ. Some do on a hard stop of a gradient
/// or at the end of a curve, where the last bits of a position decide.
pub fn check_glyphs(rgba: Vec<u8>, percent: f64) -> Result<(), String> {
    let expected = decode_png(GLYPHS, 512)?;
    let actual = Rgba { rgba, ..expected };
    let picture = compare("glyphs", &expected, &actual);
    let transparent = |image: &Rgba| pixels(image).iter().filter(|pixel| pixel[3] == 0).count();
    let (clear, drawn) = (transparent(&expected), transparent(&actual));
    if picture.percent > percent || clear.abs_diff(drawn) > expected.rgba.len() / 1000 {
        return Err(format!(
            "{}; {clear} pixels are to be transparent, {drawn} are",
            picture.message
        ));
    }
    Ok(())
}
