//! What hinting does to outlines.

use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    instance::{LocationRef, NormalizedCoord, Size},
    outline::{Engine, GlyphStyles, HintingInstance, HintingOptions, SmoothMode, Target},
};

use super::{blob_curves, glyph_ids, with_tables};
use crate::render::glyph::{
    GlyphData, GlyphError, OutlineBuilder, SYNTHETIC_BOLD, bounds, font::outline_glyphs,
    format::FINEST_EM_PER_UNIT, glyph_styles, hinting_instance, prepare_outline, reference,
    uses_own_hints,
};

const SIZES: [u8; 5] = [9, 12, 16, 24, 48];

/// A font to hint.
struct Case {
    name: &'static str,
    font: FontRef<'static>,
    /// The glyphs to test.
    glyphs: Vec<GlyphId>,
    /// The styles of the autohinter, if the font has no hints of its own.
    styles: Option<GlyphStyles>,
}

/// The font in `bytes` with the glyphs of `characters`, or all glyphs if there
/// are none.
fn case(name: &'static str, bytes: &'static [u8], characters: &str) -> Case {
    let font = FontRef::new(bytes).unwrap();
    let glyphs = if characters.is_empty() {
        glyph_ids(&font).collect()
    } else {
        let charmap = font.charmap();
        characters
            .chars()
            .map(|c| charmap.map(c).unwrap())
            .collect()
    };
    let styles = (!uses_own_hints(&font)).then(|| glyph_styles(&font).unwrap());
    Case {
        name,
        font,
        glyphs,
        styles,
    }
}

/// The fonts whose hints put horizontal edges on the grid: TrueType
/// bytecode, and the autohinter on an unhinted TrueType font.
fn grid_fitted_fonts() -> [Case; 4] {
    [
        case("Tinos", font_test_data::TINOS_SUBSET, "ABab"),
        case("Cousine", font_test_data::COUSINE_HINT_SUBSET, ""),
        case("tthint", font_test_data::TTHINT_SUBSET, ""),
        case(
            "autohinted",
            font_test_data::NOTOSERIF_AUTOHINT_SHAPING,
            "Hfix",
        ),
    ]
}

fn cff_font() -> Case {
    case("CFF", font_test_data::NOTO_SANS_JP_CFF, "")
}

/// The blob of `glyph`, prepared with `hinting`, if it has one.
fn prepared(case: &Case, glyph: GlyphId, hinting: Option<&HintingInstance>) -> Option<Vec<u32>> {
    let mut data = GlyphData::new();
    let outline = prepare_outline(
        &case.font,
        glyph,
        &[],
        hinting,
        0.0,
        &mut OutlineBuilder::new(),
        &mut data,
    )
    .unwrap()?;
    Some(data.blob(outline.offset).to_vec())
}

fn curves(blob: &[u32]) -> Vec<[[f32; 2]; 3]> {
    blob_curves(blob)
        .into_iter()
        .map(|(_, points)| points)
        .collect()
}

#[test]
fn hinted_glyphs_have_their_top_and_bottom_edges_on_whole_pixels() {
    for case in grid_fitted_fonts() {
        let mut edges = 0;
        for ppem in SIZES {
            let instance = hinting_instance(&case.font, ppem, &[], case.styles.as_ref());
            let instance = instance.unwrap();
            let pixels = f32::from(ppem);
            for &glyph in &case.glyphs {
                let Some(blob) = prepared(&case, glyph, Some(&instance)) else {
                    continue;
                };
                // Light hinting keeps stem widths, so only one edge of a
                // stem is snapped, and short segments are interpolated;
                // flat bottoms and tops are the alignment zones.
                let [_, bottom, _, top] = bounds(&blob);
                for [start, control, end] in curves(&blob) {
                    let y = start[1];
                    if control[1] == y && end[1] == y && (y == bottom || y == top) {
                        let height = y * pixels;
                        assert!(
                            (height - height.round()).abs() <= 0.01,
                            "{} {glyph} at {ppem} ppem: an edge at {height} px",
                            case.name
                        );
                        edges += 1;
                    }
                }
            }
        }
        assert!(edges >= SIZES.len(), "{}: {edges} edges", case.name);
    }
}

#[test]
fn hinting_moves_points_vertically_only() {
    for case in grid_fitted_fonts().into_iter().chain([cff_font()]) {
        let (mut compared, mut total, mut moved) = (0, 0, false);
        for ppem in SIZES {
            let instance = hinting_instance(&case.font, ppem, &[], case.styles.as_ref());
            let instance = instance.unwrap();
            // skrifa's 26.6 rounding, and both blobs' quantization; the
            // CFF hinter's fixed-point scaling can be one step further off.
            let steps = if case.name == "CFF" { 2.0 } else { 1.0 };
            let tolerance = steps / (64.0 * f32::from(ppem)) + FINEST_EM_PER_UNIT;
            for &glyph in &case.glyphs {
                let Some(plain) = prepared(&case, glyph, None) else {
                    continue;
                };
                let hinted = prepared(&case, glyph, Some(&instance)).unwrap();
                // Not any difference: 26.6 rounding alone changes x and y.
                moved |= [1, 3]
                    .into_iter()
                    .any(|edge| (bounds(&plain)[edge] - bounds(&hinted)[edge]).abs() > tolerance);
                let (plain, hinted) = (curves(&plain), curves(&hinted));
                total += 1;
                let label = format!("{} {glyph} at {ppem} ppem", case.name);
                if case.name == "CFF" {
                    // Cubic curves split into a number of quadratic ones
                    // that depends on their shape.
                    if plain.len() == hinted.len() {
                        assert_same_x(&plain, &hinted, tolerance, &label);
                        compared += 1;
                    }
                } else {
                    assert_same_x_but_collapsed(&plain, &hinted, tolerance, &label);
                    compared += 1;
                }
            }
        }
        assert!(moved, "{}: hinting moved no bottom or top", case.name);
        assert!(
            compared >= total / 2,
            "{}: {compared} of {total} compared",
            case.name
        );
    }
}

#[track_caller]
fn assert_same_x(plain: &[[[f32; 2]; 3]], hinted: &[[[f32; 2]; 3]], tolerance: f32, label: &str) {
    for (plain, hinted) in plain.iter().zip(hinted) {
        for point in 0..3 {
            let (plain, hinted) = (plain[point][0], hinted[point][0]);
            assert!(
                (plain - hinted).abs() <= tolerance,
                "{label}: x {plain} became {hinted}"
            );
        }
    }
}

/// As [`assert_same_x`], where a hinted outline may have lost curves
/// that snapping collapsed into a point: such a curve's x is that of the
/// point.
#[track_caller]
fn assert_same_x_but_collapsed(
    plain: &[[[f32; 2]; 3]],
    hinted: &[[[f32; 2]; 3]],
    tolerance: f32,
    label: &str,
) {
    let near = |a: f32, b: f32| (a - b).abs() <= tolerance;
    let mut next = 0;
    for curve in plain {
        if let Some(hinted) = hinted.get(next)
            && (0..3).all(|point| near(curve[point][0], hinted[point][0]))
        {
            next += 1;
            continue;
        }
        let neighbors = [
            next.checked_sub(1).map(|previous| hinted[previous][2][0]),
            hinted.get(next).map(|following| following[0][0]),
        ];
        assert!(
            neighbors
                .into_iter()
                .flatten()
                .any(|x| curve.iter().all(|point| near(point[0], x))),
            "{label}: the curve {curve:?} moved horizontally"
        );
    }
    assert_eq!(next, hinted.len(), "{label}: curves were added");
}

#[test]
fn hinted_synthetic_bold_grows_horizontally_only() {
    for case in [
        case("Tinos", font_test_data::TINOS_SUBSET, "B"),
        case(
            "autohinted",
            font_test_data::NOTOSERIF_AUTOHINT_SHAPING,
            "H",
        ),
    ] {
        let glyph = case.glyphs[0];
        for ppem in SIZES {
            let instance = hinting_instance(&case.font, ppem, &[], case.styles.as_ref());
            let instance = instance.unwrap();
            let plain = bounds(&prepared(&case, glyph, Some(&instance)).unwrap());
            let mut data = GlyphData::new();
            let bold = prepare_outline(
                &case.font,
                glyph,
                &[],
                Some(&instance),
                SYNTHETIC_BOLD,
                &mut OutlineBuilder::new(),
                &mut data,
            );
            let bold = bold.unwrap().unwrap();
            assert!(bold.emboldened);
            let bold = bounds(data.blob(bold.offset));
            let label = format!("{} at {ppem} ppem", case.name);
            let grown = (bold[2] - bold[0]) - (plain[2] - plain[0]);
            assert!(
                (grown - SYNTHETIC_BOLD).abs() <= SYNTHETIC_BOLD * 0.1,
                "{label}: grew {grown} em"
            );
            assert_eq!([bold[1], bold[3]], [plain[1], plain[3]], "{label}");
        }
    }
}

#[test]
fn the_engine_follows_the_fonts_own_hints() {
    let font = |bytes| FontRef::new(bytes).unwrap();
    assert!(uses_own_hints(&font(font_test_data::TINOS_SUBSET)));
    assert!(uses_own_hints(&font(font_test_data::NOTO_SANS_JP_CFF)));
    assert!(uses_own_hints(&font(font_test_data::CANTARELL_VF_TRIMMED)));
    assert!(!uses_own_hints(&font(
        font_test_data::NOTOSERIF_AUTOHINT_SHAPING
    )));
    assert!(!uses_own_hints(&font(font_test_data::CBDT)));
}

#[test]
fn hinting_errors_are_errors() {
    let tinos = FontRef::new(font_test_data::TINOS_SUBSET).unwrap();
    let styles = glyph_styles(&tinos).unwrap();
    for styles in [None, Some(&styles)] {
        assert!(matches!(
            hinting_instance(&tinos, 0, &[], styles),
            Err(GlyphError::InvalidSize)
        ));
        assert!(hinting_instance(&tinos, u8::MAX, &[], styles).is_ok());
    }
    let bitmaps = FontRef::new(font_test_data::CBDT).unwrap();
    assert!(matches!(
        glyph_styles(&bitmaps),
        Err(GlyphError::NoOutlines)
    ));
    for styles in [None, Some(&styles)] {
        assert!(matches!(
            hinting_instance(&bitmaps, 16, &[], styles),
            Err(GlyphError::NoOutlines)
        ));
    }
    // An undefined instruction in the font program.
    let broken = with_tables(font_test_data::TINOS_SUBSET, &[(*b"fpgm", Some(&[0x8F]))]);
    let broken = FontRef::new(broken).unwrap();
    assert!(matches!(
        hinting_instance(&broken, 16, &[], None),
        Err(GlyphError::Font(_))
    ));

    // A CFF instance cannot hint a glyf glyph: an error, after which the
    // glyph prepares unhinted.
    let cff = FontRef::new(font_test_data::NOTO_SANS_JP_CFF).unwrap();
    let instance = hinting_instance(&cff, 16, &[], None).unwrap();
    let glyph = tinos.charmap().map('B').unwrap();
    let (mut builder, mut data) = (OutlineBuilder::new(), GlyphData::new());
    let words = data.words().len();
    let hinted = prepare_outline(
        &tinos,
        glyph,
        &[],
        Some(&instance),
        0.0,
        &mut builder,
        &mut data,
    );
    assert!(matches!(hinted, Err(GlyphError::Font(_))), "{hinted:?}");
    assert_eq!(data.words().len(), words);
    let plain = prepare_outline(&tinos, glyph, &[], None, 0.0, &mut builder, &mut data);
    assert!(plain.unwrap().is_some());
}

#[test]
fn hinted_outlines_honor_variable_coordinates() {
    let locations = [-1.0, 1.0].map(|value| vec![NormalizedCoord::from_f32(value)]);
    for (name, bytes) in [
        ("cff2 variable", font_test_data::CANTARELL_VF_TRIMMED),
        ("glyf variable", font_test_data::VAZIRMATN_VAR),
    ] {
        let font = FontRef::new(bytes).unwrap();
        let styles = glyph_styles(&font).unwrap();
        let (mut builder, mut data) = (OutlineBuilder::new(), GlyphData::new());
        let mut prepare = |glyph, coords: &[NormalizedCoord], hinting: Option<&HintingInstance>| {
            let outline =
                prepare_outline(&font, glyph, coords, hinting, 0.0, &mut builder, &mut data);
            outline
                .unwrap()
                .map(|outline| data.blob(outline.offset).to_vec())
        };
        for styles in [None, Some(&styles)] {
            let (mut differ, mut compared) = (0, 0);
            for ppem in [12, 24] {
                // As for CFF in `hinting_moves_points_vertically_only`.
                let tolerance = 2.0 / (64.0 * f32::from(ppem)) + FINEST_EM_PER_UNIT;
                let instances = locations.clone().map(|coords| {
                    let instance = hinting_instance(&font, ppem, &coords, styles).unwrap();
                    (coords, instance)
                });
                for glyph in glyph_ids(&font) {
                    let blobs = instances.each_ref().map(|(coords, instance)| {
                        let plain = prepare(glyph, coords, None);
                        let hinted = prepare(glyph, coords, Some(instance));
                        (plain, hinted)
                    });
                    let [(Some(_), Some(first)), (Some(_), Some(second))] = &blobs else {
                        continue;
                    };
                    differ += usize::from(first != second);
                    for (coords, (plain, hinted)) in locations.iter().zip(&blobs) {
                        let (plain, hinted) = (
                            curves(plain.as_ref().unwrap()),
                            curves(hinted.as_ref().unwrap()),
                        );
                        if plain.len() == hinted.len() {
                            let label = format!("{name} {glyph} at {ppem} ppem, {coords:?}");
                            assert_same_x(&plain, &hinted, tolerance, &label);
                            compared += 1;
                        }
                    }
                }
            }
            let engine = if styles.is_some() { "auto" } else { "own" };
            assert!(differ > 0, "{name} {engine}: no glyph varies");
            assert!(compared > 0, "{name} {engine}: nothing compared");
        }
    }
}

/// For each flat bottom and top of a blob at least two pixels long, its
/// height in pixels and the coverage of the pixel on the grid that it
/// reaches into (edges within 0.01 px of the grid reach into none): the
/// pixel past it is empty when it lies on the grid.
fn coverage_past_edges(blob: &[u32], pixels: f32) -> Vec<(f32, f32)> {
    let [_, bottom, _, top] = bounds(blob);
    curves(blob)
        .into_iter()
        .filter(|[start, control, end]| {
            let y = start[1];
            control[1] == y
                && end[1] == y
                && (y == bottom || y == top)
                && (end[0] - start[0]).abs() * pixels >= 2.0
        })
        .map(|[start, _, end]| {
            let height = start[1] * pixels;
            let row = if start[1] == top {
                (height + 0.01).floor() + 0.5
            } else {
                (height - 0.01).ceil() - 0.5
            };
            let center = [(start[0] + end[0]) / 2.0, row / pixels];
            let coverage = reference::coverage(blob, center, [1.0 / pixels; 2]);
            (height, coverage)
        })
        .collect()
}

#[test]
fn the_reference_inks_nothing_past_hinted_bottoms_and_tops() {
    let mut blurred = 0;
    for case in grid_fitted_fonts() {
        let mut edges = 0;
        for ppem in SIZES {
            let instance = hinting_instance(&case.font, ppem, &[], case.styles.as_ref());
            let instance = instance.unwrap();
            let pixels = f32::from(ppem);
            for &glyph in &case.glyphs {
                let Some(plain) = prepared(&case, glyph, None) else {
                    continue;
                };
                let hinted = prepared(&case, glyph, Some(&instance)).unwrap();
                for (height, past) in coverage_past_edges(&hinted, pixels) {
                    // The blob's quantization leaves an edge up to 0.003
                    // px off the grid.
                    let label = format!("{} {glyph} at {ppem} ppem, {height} px", case.name);
                    assert!(past <= 0.01, "{label}: {past} past the edge");
                    edges += usize::from(height != 0.0);
                }
                let plain = coverage_past_edges(&plain, pixels);
                blurred += plain.iter().filter(|(_, past)| *past > 0.01).count();
            }
        }
        assert!(edges > 0, "{}: no edge off the baseline", case.name);
    }
    // Unhinted, the same check fails.
    assert!(blurred > 0);
}

#[test]
fn an_unscaled_instance_prepares_in_em() {
    // `hinting_instance` makes none, but a caller can.
    for case in [
        case("Tinos", font_test_data::TINOS_SUBSET, "ABab"),
        cff_font(),
    ] {
        let outlines = outline_glyphs(&case.font).unwrap();
        let styles = glyph_styles(&case.font).unwrap();
        for engine in [Engine::Interpreter, Engine::Auto(Some(styles))] {
            let options = HintingOptions {
                engine,
                target: Target::Smooth {
                    mode: SmoothMode::Light,
                    symmetric_rendering: true,
                    preserve_linear_metrics: true,
                },
            };
            let instance =
                HintingInstance::new(&outlines, Size::unscaled(), LocationRef::default(), options)
                    .unwrap();
            for &glyph in &case.glyphs {
                let Some(plain) = prepared(&case, glyph, None) else {
                    continue;
                };
                let hinted = prepared(&case, glyph, Some(&instance)).unwrap();
                let (plain, hinted) = (bounds(&plain), bounds(&hinted));
                for (plain, hinted) in plain.into_iter().zip(hinted) {
                    assert!(
                        (plain - hinted).abs() <= 0.01,
                        "{} {glyph}: {plain:?} became {hinted:?}",
                        case.name
                    );
                }
            }
        }
    }
}
