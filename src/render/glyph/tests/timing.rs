//! Prints how long preparing glyphs takes. Run these with
//! `--ignored --nocapture`, in release mode.

use std::time::Instant;

use skrifa::{FontRef, GlyphId, MetadataProvider, outline::HintingInstance};

use super::{blob_curves, prepared_glyphs, test_fonts};
use crate::render::glyph::{
    GlyphData, OutlineBuilder, glyph_styles, hinting_instance, prepare_outline,
};

/// The time and size of a Latin glyph and of the densest glyph of the test
/// fonts.
#[test]
#[ignore]
fn preparing_a_glyph_takes_microseconds() {
    let fonts = test_fonts();
    let latin = (
        &fonts[0].1,
        fonts[0].1.charmap().map('a').unwrap(),
        Vec::new(),
    );
    let mut data = GlyphData::new();
    let densest = prepared_glyphs(&mut data)
        .into_iter()
        .max_by_key(|glyph| blob_curves(data.blob(glyph.offset)).len())
        .unwrap();
    let mut builder = OutlineBuilder::new();
    for (label, font, glyph, coords) in [
        ("Latin 'a'", latin.0, latin.1, &latin.2),
        (densest.name, &densest.font, densest.glyph, &densest.coords),
    ] {
        let iterations = 2_000;
        let mut data = GlyphData::new();
        let before = data.words().len();
        let start = Instant::now();
        for _ in 0..iterations {
            prepare_outline(font, glyph, coords, None, 0.0, &mut builder, &mut data).unwrap();
        }
        let microseconds = start.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
        let words = (data.words().len() - before) / iterations as usize;
        let offset = before as u32;
        let curves = blob_curves(data.blob(offset)).len();
        println!(
            "{label} {glyph}: {microseconds:.1} µs, {} bytes, {curves} curves",
            words * 4
        );
    }
}

/// The time of a glyph hinted at 16 ppem and unhinted, per engine, and of
/// creating a hinting instance and the styles of the autohinter.
#[test]
#[ignore]
fn hinting_a_glyph_takes_microseconds() {
    let font = |bytes| FontRef::new(bytes).unwrap();
    let (tinos, autohinted, cff) = (
        font(font_test_data::TINOS_SUBSET),
        font(font_test_data::NOTOSERIF_AUTOHINT_SHAPING),
        font(font_test_data::NOTO_SANS_JP_CFF),
    );
    let a = tinos.charmap().map('a').unwrap();
    let h = autohinted.charmap().map('H').unwrap();
    let ppem = 16;
    fn time(iterations: u32, mut run: impl FnMut()) -> f64 {
        let start = Instant::now();
        for _ in 0..iterations {
            run();
        }
        start.elapsed().as_secs_f64() * 1e6 / f64::from(iterations)
    }
    for (label, font, glyph, autohinter) in [
        ("TrueType bytecode, Tinos 'a'", &tinos, a, false),
        ("autohinter, Tinos 'a'", &tinos, a, true),
        ("autohinter, Noto Serif 'H'", &autohinted, h, true),
        ("CFF, Noto Sans JP glyph 34", &cff, GlyphId::new(34), false),
    ] {
        let styles = autohinter.then(|| glyph_styles(font).unwrap());
        let instance_time = time(200, || {
            drop(hinting_instance(font, ppem, &[], styles.as_ref()).unwrap())
        });
        let instance = hinting_instance(font, ppem, &[], styles.as_ref()).unwrap();
        let mut builder = OutlineBuilder::new();
        let mut prepare = |hinting: Option<&HintingInstance>| {
            let mut data = GlyphData::new();
            time(2_000, || {
                prepare_outline(font, glyph, &[], hinting, 0.0, &mut builder, &mut data)
                    .unwrap()
                    .unwrap();
            })
        };
        let unhinted = prepare(None);
        let hinted = prepare(Some(&instance));
        let styles = if autohinter {
            let styles_time = time(20, || drop(glyph_styles(font).unwrap()));
            format!(", styles {styles_time:.1} µs")
        } else {
            String::new()
        };
        println!(
            "{label}: unhinted {unhinted:.1} µs, hinted {hinted:.1} µs ({:.2}×), \
             instance {instance_time:.1} µs{styles}",
            hinted / unhinted
        );
    }
}
