//! Glyphs, decorations and text blocks.

use super::{super::color::encoded_color, *};
use crate::{
    render::text::NO_CLIP,
    test_support::{Random, TestFonts},
};

#[test]
fn text_is_hinted_only_with_hinting_and_up_to_the_largest_hinted_size() {
    use crate::render::text::MAX_HINTED_SIZE;
    // The glyphs of one text without hinting, and then with hinting from the
    // same cache.
    let outlines = |size: u8| {
        let document = painted(
            &format!("body {{ margin: 0; font: {size}px Ahem }}"),
            "<p>X</p>",
            1.0,
        );
        let mut glyphs = GlyphCache::default();
        let plain = encode(&document, &mut glyphs, false, &|_| None);
        let hinted = encode(&document, &mut glyphs, true, &|_| None);
        let offsets = |encoded: &Encoded| -> Vec<u32> {
            encoded.glyphs.iter().map(|glyph| glyph.glyph).collect()
        };
        assert!(!plain.glyphs.is_empty());
        (offsets(&plain), offsets(&hinted))
    };
    for size in [10, MAX_HINTED_SIZE] {
        let (plain, hinted) = outlines(size);
        assert_ne!(plain, hinted, "{size}px");
    }
    let (plain, hinted) = outlines(MAX_HINTED_SIZE + 1);
    assert_eq!(plain, hinted);
}

#[test]
fn text_under_a_transform_is_hinted_and_snapped_only_under_a_translation_by_whole_pixels() {
    let glyphs = |transform: &str| {
        let css = format!(
            "body {{ margin: 0.3px; font: 11px Ahem }} p {{ margin: 0; padding-top: 0.3px; transform: {transform} }}"
        );
        let document = painted(&css, "<p>X</p>", 1.0);
        let mut cache = GlyphCache::default();
        let glyph = |hinting, cache: &mut GlyphCache| {
            encode(&document, cache, hinting, &|_| None).glyphs[0]
        };
        let (plain, hinted) = (glyph(false, &mut cache), glyph(true, &mut cache));
        (plain.glyph != hinted.glyph, hinted.origin[1].fract() == 0.0)
    };
    for transform in ["none", "translate(5px, -3px)", "rotate(0)"] {
        assert_eq!(glyphs(transform), (true, true), "{transform}");
    }
    for transform in ["translate(0.5px, 0)", "scale(2)", "rotate(90deg)"] {
        assert_eq!(glyphs(transform), (false, false), "{transform}");
    }
}

#[test]
fn text_without_ink_makes_no_batch_and_no_block() {
    // The space between the two boxes is a text of the inline root.
    let encoded = encoded(
        "div { background: red } span { display: inline-block; width: 5px; height: 5px; background: blue }",
        "<div><span></span> <span></span></div>",
    );
    assert_eq!(
        encoded.batches,
        [Batch::Quads {
            range: 0..3,
            image: None
        }]
    );
    assert!(encoded.glyphs.is_empty() && encoded.blocks.is_empty());
}

#[test]
fn text_is_placed_in_pixels_with_its_decorations_and_its_clip() {
    let document = painted(
        "body { margin: 0; font: 10px Ahem; color: #336699 } p { margin: 0 } \
         #o { overflow: hidden; width: 15px } u { color: #ff0000 }",
        "<p>x</p><div id=\"o\"><u>ab</u></div>",
        2.0,
    );
    let encoded = encode(&document, &mut GlyphCache::default(), true, &|_| None);
    assert_eq!(encoded.size, (1600, 1200));
    // The em square of Ahem is 0.8 em above the baseline. So the baseline of
    // the first line is at 8 CSS px, which are 16 pixels.
    let glyphs = &encoded.glyphs;
    assert_eq!(glyphs[0].origin, [0.0, 16.0]);
    assert_eq!(glyphs[0].x, [20.0, 0.0]);
    assert_eq!(glyphs[0].y, [0.0, -20.0]);
    let unit = |byte: u8| f32::from(byte) / 255.0;
    assert_eq!(glyphs[0].color, [unit(0x33), unit(0x66), unit(0x99), 1.0]);
    assert_eq!(glyphs[0].block, 0);
    // `ab` is on the second line, under its underline, in the second block.
    let second: Vec<&GlyphInstance> = glyphs.iter().filter(|glyph| glyph.block == 1).collect();
    assert_eq!(second.len(), 3, "{second:?}");
    assert_eq!(second[0].color, [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(second[0].x, [40.0, 0.0]);
    assert_eq!(second[1].origin, [0.0, 36.0]);
    assert_eq!(second[2].origin, [20.0, 36.0]);
    assert_eq!(encoded.blocks[0].clip_pixels, NO_CLIP);
    assert_eq!(encoded.blocks[1].clip_pixels, [0.0, 20.0, 30.0, 40.0]);
}

#[test]
fn only_the_selected_glyphs_of_the_field_with_the_selection_take_its_color() {
    let mut fonts = TestFonts::ahem();
    let css = "body { margin: 0; font: 10px Ahem; color: rgb(0, 90, 0) } \
               input { font: inherit; color: inherit }";
    let mut document = painted(css, "<p>abcd</p><input id=t value=abcd><p>abcd</p>", 1.0);
    let field = document.dom().element_by_id("t").unwrap();
    assert!(document.focus(field));
    assert!(document.set_selection_range(field, 1, 3));
    document.update(&mut fonts.env());
    let encoded = encode(&document, &mut GlyphCache::default(), true, &any_image);
    let text = encoded_color([0, 90, 0, 255]);
    let other: Vec<usize> = (0..encoded.glyphs.len())
        .filter(|&index| encoded.glyphs[index].color != text)
        .collect();
    assert_eq!(encoded.glyphs.len(), 12);
    assert_eq!(other, [5, 6]);
}

/// The styles of the documents of [`random_text`].
const STREAMED_CSS: &str = "body { margin: 0; font: 16px Tinos } \
    p { margin: 0; width: 150px; color: rgba(200, 80, 0, 0.8) } \
    .f0 { font-family: Tinos } .f1 { font-family: Cantarell } .f2 { font-family: Colr } \
    .f3 { font-family: Cbdt } .f4 { font-family: Sbix } \
    .s0 { font-size: 11.3px } .s1 { font-size: 16px } .s2 { font-size: 60px } \
    .w0 { font-weight: 400 } .w1 { font-weight: 550 } .w2 { font-weight: 900 } \
    .i { font-style: italic } .c { color: rgb(0, 90, 200) } \
    .u { text-decoration: underline line-through red } \
    .turned { transform: rotate(7deg) } .cut { overflow: hidden; border-radius: 4px }";

/// Fonts with outlines, with variations, with color layers, and with two kinds
/// of bitmaps.
struct ManyFonts {
    fonts: crate::Fonts,
    layout: parley::LayoutContext<u32>,
    /// The characters of each font.
    letters: Vec<Vec<char>>,
}

impl ManyFonts {
    fn new() -> Self {
        let mut fonts = crate::Fonts::default();
        let letters = [
            ("Tinos", font_test_data::TINOS_SUBSET),
            ("Cantarell", font_test_data::CANTARELL_VF_TRIMMED),
            ("Colr", font_test_data::COLRV0V1),
            ("Cbdt", font_test_data::CBDT),
            ("Sbix", font_test_data::NOTO_HANDWRITING_SBIX),
        ]
        .map(|(family, data)| {
            fonts.load_as(family, data).unwrap();
            letters_of(data)
        })
        .into();
        Self {
            fonts,
            layout: parley::LayoutContext::new(),
            letters,
        }
    }

    fn update(&mut self, document: &mut Document) {
        let generation = self.fonts.generation();
        let (fonts, _, default_family, languages) = self.fonts.parts();
        document.update(&mut crate::FontEnv {
            fonts,
            default_family,
            languages,
            generation,
            layout: &mut self.layout,
        });
    }

    /// A few letters of the font at `font`, and spaces.
    fn text(&self, random: &mut Random, font: usize) -> String {
        let letters = &self.letters[font];
        (0..1 + random.below(8))
            .map(|_| match random.below(5) {
                0 => ' ',
                _ => letters[random.below(letters.len())],
            })
            .collect()
    }
}

/// The visible characters of a font that need no escape in HTML.
fn letters_of(font: &[u8]) -> Vec<char> {
    use skrifa::MetadataProvider;
    let font = skrifa::FontRef::new(font).unwrap();
    let codes = font.charmap().mappings().map(|(code, _)| code);
    let mut letters: Vec<char> = codes
        .filter_map(char::from_u32)
        .filter(|c| *c > ' ' && !c.is_control() && !"<&".contains(*c))
        .collect();
    letters.sort_unstable();
    letters
}

/// The bodies of two documents that show the same text, and the font of each
/// of their spans.
///
/// The runs of the first document are streamed. In the second, each paragraph
/// has an element with a layer of its own. It paints nothing, but its runs are
/// sorted before they are encoded.
fn random_text(random: &mut Random, fonts: &ManyFonts) -> ([String; 2], Vec<usize>) {
    let (mut streamed, mut sorted) = (String::new(), String::new());
    let mut kinds = Vec::new();
    for _ in 0..2 + random.below(3) {
        let mut spans = String::new();
        for _ in 0..1 + random.below(5) {
            let font = random.below(5);
            let (size, weight) = (random.below(3), random.below(3));
            let more = random.pick(&["", "i", "c", "u", "i u"]);
            let text = fonts.text(random, font);
            kinds.push(font);
            spans += &format!("<span class=\"f{font} s{size} w{weight} {more}\">.{text}</span>");
        }
        let class = random.pick(&["", "", "turned", "cut", "u"]);
        streamed += &format!("<p class=\"{class}\">{spans}</p>");
        sorted += &format!("<p class=\"{class}\">{spans}<b style=\"position: relative\"></b></p>");
    }
    ([streamed, sorted], kinds)
}

/// Replaces the text of the span at `index`. The text of every span starts
/// with a dot.
fn set_span_text(document: &mut Document, index: usize, text: &str) {
    let dom = document.dom();
    let node = dom
        .descendants(dom.root())
        .filter(|&node| dom.text(node).is_some_and(|text| text.starts_with('.')))
        .nth(index)
        .unwrap();
    document
        .dom_mut()
        .set_text(node, &format!(".{text}"))
        .unwrap();
}

/// For each text of the document, whether its runs are streamed.
fn streams(document: &Document) -> Vec<bool> {
    let items = document.display_list().items.iter();
    items
        .filter_map(|item| match item {
            Item::Text { inline, .. } => document.inline(*inline),
            _ => None,
        })
        .map(|inline| inline.layered_spans(0).next().is_none())
        .collect()
}

/// The glyphs without their places in the glyph cache.
fn placed(encoded: &Encoded) -> Vec<GlyphInstance> {
    let unnamed = |glyph: &GlyphInstance| {
        let mut glyph = *glyph;
        (glyph.glyph, glyph.paint) = (0, 0);
        glyph
    };
    encoded.glyphs.iter().map(unnamed).collect()
}

/// How often the test below saw what it is about.
#[derive(Default, Debug)]
struct Seen {
    color_layers: usize,
    bitmaps: usize,
    slanted: usize,
    patches: usize,
}

impl Seen {
    fn count(&mut self, glyphs: &[GlyphInstance]) {
        for glyph in glyphs {
            let color = glyph.flags & GlyphInstance::COLOR_LAYER != 0;
            let bitmap = color && glyph.color == [glyph.color[3]; 4];
            self.color_layers += usize::from(color && !bitmap);
            self.bitmaps += usize::from(bitmap);
            self.slanted += usize::from(glyph.y[0] != 0.0);
        }
    }
}

#[test]
fn streamed_text_of_many_fonts_encodes_as_the_sorted_runs_do_whole_and_patched() {
    let mut fonts = ManyFonts::new();
    let mut seen = Seen::default();
    for seed in 0..80 {
        let mut random = Random::new(seed);
        let (bodies, kinds) = random_text(&mut random, &fonts);
        let viewport = Viewport {
            width: 400.0,
            height: 600.0,
            scale: [1.0, 1.25, 2.0][random.below(3)],
        };
        let [mut streamed, mut sorted] =
            bodies.map(|body| new_document(STREAMED_CSS, &body, viewport));
        fonts.update(&mut streamed);
        fonts.update(&mut sorted);
        let mut glyphs = GlyphCache::default();
        let mut encoded = encode(&streamed, &mut glyphs, true, &any_image);
        for step in 0..6 {
            if step > 0 {
                let at = random.below(kinds.len());
                let text = fonts.text(&mut random, kinds[at]);
                for document in [&mut streamed, &mut sorted] {
                    set_span_text(document, at, &text);
                    fonts.update(document);
                }
                if patch(&mut encoded, &streamed, &mut glyphs, true, &any_image) {
                    seen.patches += 1;
                } else {
                    encoded = encode(&streamed, &mut glyphs, true, &any_image);
                }
            }
            assert!(streams(&streamed).iter().all(|streams| *streams));
            assert!(streams(&sorted).iter().all(|streams| !*streams));
            let expected = encode(&sorted, &mut glyphs, true, &any_image);
            let fresh = encode(&streamed, &mut GlyphCache::default(), true, &any_image);
            let when = format!("seed {seed}, step {step}");
            assert_eq!(encoded.glyphs, expected.glyphs, "{when}");
            assert_eq!(encoded.blocks, expected.blocks, "{when}");
            assert_eq!(encoded.batches, expected.batches, "{when}");
            // A cache that other texts filled places the same glyphs.
            assert_eq!(placed(&encoded), placed(&fresh), "{when}");
            seen.count(&encoded.glyphs);
        }
    }
    let counts = [seen.color_layers, seen.bitmaps, seen.slanted, seen.patches];
    assert!(counts.iter().all(|count| *count > 100), "{seen:?}");
}
