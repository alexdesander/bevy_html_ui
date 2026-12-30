use std::collections::HashMap;

use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    color::{Brush, ColorPainter, ColorStop, Extend, Transform},
    instance::NormalizedCoord,
    raw::{
        TableProvider,
        types::{BoundingBox, Point},
    },
};

use super::{
    ColorLayer, Fill, MAX_LAYERS,
    flatten::{FOREGROUND, Flattener, Target},
    prepare_color,
};
use crate::render::glyph::{
    GlyphData, GlyphError, OutlineBuilder,
    format::{
        EXTEND_PAD, EXTEND_REFLECT, EXTEND_REPEAT, MAX_STOPS, PAINT_HEADER_WORDS, PAINT_LINEAR,
        PAINT_MASK_WORD, PAINT_RADIAL, PAINT_STOP_WORDS, PAINT_SWEEP, PaintHeader,
    },
    prepare_outline, reference,
    tests::{assert_near, outline_words, test_fonts},
};

fn colr_font() -> FontRef<'static> {
    FontRef::new(font_test_data::COLRV0V1).unwrap()
}

/// Flattens glyph `id` into fresh data.
///
/// Returns the data, the layers and what was approximated.
fn flatten(
    font: &FontRef,
    id: u32,
    coords: &[NormalizedCoord],
) -> (GlyphData, Vec<ColorLayer>, Option<&'static str>) {
    let (mut builder, mut data, mut layers) = (OutlineBuilder::new(), GlyphData::new(), Vec::new());
    let flattened = prepare_color(
        font,
        GlyphId::new(id),
        coords,
        &mut HashMap::new(),
        &mut builder,
        &mut data,
        &mut layers,
    );
    let color_glyph = flattened.unwrap().expect("the glyph has COLR data");
    (data, layers, color_glyph.approximation)
}

/// The outline blob of glyph `id`, prepared on its own.
fn own_outline(font: &FontRef, id: u32) -> Vec<u32> {
    let mut data = GlyphData::new();
    let mut builder = OutlineBuilder::new();
    let prepared = prepare_outline(
        font,
        GlyphId::new(id),
        &[],
        None,
        0.0,
        &mut builder,
        &mut data,
    );
    outline_words(&data, prepared.unwrap().unwrap().offset).to_vec()
}

/// What the paint blob of a fill holds.
struct ReadGradient<'a> {
    blob: &'a [u32],
    kind: u32,
    extend: u32,
    /// The offset and RGBA of each stop.
    stops: Vec<(f32, [f32; 4])>,
    /// The mask of the stops with the color of the text.
    mask: u32,
}

/// Reads the paint blob of a gradient fill.
fn gradient(data: &GlyphData, fill: Fill) -> ReadGradient<'_> {
    let Fill::Paint(offset) = fill else {
        panic!("{fill:?} is not a gradient");
    };
    let blob = data.blob(offset);
    let header = PaintHeader::from_word(blob[0]);
    let stops = blob[PAINT_HEADER_WORDS..PAINT_HEADER_WORDS + header.stops * PAINT_STOP_WORDS]
        .as_chunks::<PAINT_STOP_WORDS>()
        .0
        .iter()
        .map(|stop| {
            let float = |index: usize| f32::from_bits(stop[index]);
            (float(0), [float(1), float(2), float(3), float(4)])
        })
        .collect();
    ReadGradient {
        blob,
        kind: header.kind,
        extend: header.extend,
        stops,
        mask: blob[PAINT_MASK_WORD],
    }
}

#[track_caller]
fn assert_close(actual: [f32; 4], expected: [f32; 4], what: &str) {
    assert_near(&actual, &expected, 1e-3, what);
}

// Palette 0 of the COLR test font, decoded from sRGB to linear light.
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const ORANGE: [f32; 4] = [1.0, 0.376262, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 0.215861, 0.0, 1.0];
const WHITE: [f32; 4] = [1.0; 4];
const SLATE: [f32; 4] = [0.028426, 0.078187, 0.078187, 1.0];
const LINEN: [f32; 4] = [0.955973, 0.871367, 0.791298, 1.0];

/// The color halfway between two opaque colors.
fn mix(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [0, 1, 2, 3].map(|channel| (a[channel] + b[channel]) * 0.5)
}

/// Runs `paint` on a flattener for the COLR test font.
///
/// Returns the data, the layers and what was approximated.
fn painted(
    paint: impl FnOnce(&mut Flattener),
) -> (GlyphData, Vec<ColorLayer>, Option<&'static str>) {
    let (data, layers, approximation, error) = painted_or_failed(paint);
    assert!(error.is_none(), "{error:?}");
    (data, layers, approximation)
}

/// Like [`painted`], but also returns the error that ended the glyph.
fn painted_or_failed(
    paint: impl FnOnce(&mut Flattener),
) -> (
    GlyphData,
    Vec<ColorLayer>,
    Option<&'static str>,
    Option<GlyphError>,
) {
    let font = colr_font();
    let palettes = font.color_palettes();
    let palette = palettes.get(0).unwrap();
    let (mut builder, mut data, mut layers) = (OutlineBuilder::new(), GlyphData::new(), Vec::new());
    let mut clips = HashMap::new();
    let target = Target {
        outlines: &mut clips,
        builder: &mut builder,
        data: &mut data,
        layers: &mut layers,
    };
    let mut flattener = Flattener::new(&font, &[], palette.colors(), 1.0 / 1000.0, target);
    paint(&mut flattener);
    let (approximation, error) = (flattener.approximation, flattener.error);
    (data, layers, approximation, error)
}

const SOLID: Brush<'static> = Brush::Solid {
    palette_index: 0,
    alpha: 1.0,
};

#[test]
fn a_colrv0_glyph_flattens_into_solid_layers_bottom_first() {
    let font = colr_font();
    // Colored circles: seven circles in rainbow colors over a black glyph.
    let (data, layers, approximation) = flatten(&font, 168, &[]);
    assert_eq!(approximation, None);
    let expected = [
        (176, RED),
        (175, [1.0, 0.376262, 0.0, 1.0]),
        (174, [1.0, 1.0, 0.0, 1.0]),
        (173, GREEN),
        (172, [0.0, 0.0, 1.0, 1.0]),
        (171, [0.070360, 0.0, 0.223228, 1.0]),
        (170, [0.854993, 0.223228, 0.854993, 1.0]),
        (5, [0.0, 0.0, 0.0, 1.0]),
    ];
    assert_eq!(layers.len(), expected.len());
    for (layer, (glyph, color)) in layers.iter().zip(expected) {
        assert_eq!(outline_words(&data, layer.glyph), own_outline(&font, glyph));
        assert_eq!(layer.transform, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let Fill::Color(actual) = layer.fill else {
            panic!("{:?} is not solid", layer.fill);
        };
        assert_close(actual, color, &format!("layer {glyph}"));
    }
}

#[test]
fn linear_gradients_keep_their_stops_and_extend_modes() {
    let font = colr_font();
    // From 0 to 307 units along x, green, white and red at 0, 0.5 and 1.
    for (id, extend, beyond) in [
        (90, EXTEND_PAD, RED),
        (91, EXTEND_REPEAT, mix(GREEN, WHITE)),
        (92, EXTEND_REFLECT, mix(WHITE, RED)),
    ] {
        let (data, layers, _) = flatten(&font, id, &[]);
        let [layer] = layers[..] else {
            panic!("one layer expected");
        };
        assert_eq!(outline_words(&data, layer.glyph), own_outline(&font, 2));
        let read = gradient(&data, layer.fill);
        let (blob, stops) = (read.blob, read.stops);
        assert_eq!(
            (read.kind, read.extend, read.mask),
            (PAINT_LINEAR, extend, 0)
        );
        let offsets: Vec<f32> = stops.iter().map(|(offset, _)| *offset).collect();
        assert_eq!(offsets, [0.0, 0.5, 1.0]);
        for ((_, actual), expected) in stops.iter().zip([GREEN, WHITE, RED]) {
            assert_close(*actual, expected, "stop");
        }
        let at = |t: f32| reference::paint(blob, [t * 0.307, 0.5], WHITE);
        assert_close(at(0.0), GREEN, "t = 0");
        assert_close(at(0.25), mix(GREEN, WHITE), "t = 0.25");
        assert_close(at(0.5), WHITE, "t = 0.5");
        assert_close(at(1.25), beyond, "t = 1.25");
    }
}

#[test]
fn radial_gradients_keep_their_circles_and_extend_modes() {
    let font = colr_font();
    // Concentric at (166, 768) units, radii 0 and 256.
    for (id, extend, beyond) in [
        (93, EXTEND_PAD, RED),
        (94, EXTEND_REPEAT, mix(GREEN, WHITE)),
        (95, EXTEND_REFLECT, mix(WHITE, RED)),
    ] {
        let (data, layers, _) = flatten(&font, id, &[]);
        let read = gradient(&data, layers[0].fill);
        let blob = read.blob;
        assert_eq!((read.kind, read.extend), (PAINT_RADIAL, extend));
        let at = |t: f32| reference::paint(blob, [0.166, 0.768 + t * 0.256], WHITE);
        assert_close(at(0.0), GREEN, "the center");
        assert_close(at(0.25), mix(GREEN, WHITE), "t = 0.25");
        assert_close(at(1.25), beyond, "t = 1.25");
    }
    // Circles at (400, 500) with radius 100 and (700, 500) with radius 200.
    let (data, layers, _) = flatten(&font, 96, &[]);
    let blob = gradient(&data, layers[0].fill).blob;
    // The left edge of the start circle, and the left edge of the circle
    // at t = 2, which is drawn over the start circle's right edge.
    assert_close(reference::paint(blob, [0.3, 0.5], WHITE), GREEN, "left");
    assert_close(reference::paint(blob, [0.7, 0.5], WHITE), RED, "right");
    // Outside the cone nothing is drawn.
    assert_eq!(reference::paint(blob, [0.3, 0.9], WHITE), [0.0; 4]);
}

#[test]
fn sweep_gradients_turn_clockwise_from_their_start_angle() {
    let font = colr_font();
    // Around (500, 600) units, clockwise from 90° (down) to 270° (up):
    // slate gray, red, blue and linen.
    let (data, layers, _) = flatten(&font, 12, &[]);
    let read = gradient(&data, layers[0].fill);
    let blob = read.blob;
    assert_eq!(
        (read.kind, read.extend, read.stops.len()),
        (PAINT_SWEEP, EXTEND_PAD, 4)
    );
    let at = |x: f32, y: f32| reference::paint(blob, [x, y], WHITE);
    assert_close(at(0.5, 0.3), SLATE, "below");
    assert_close(at(0.2, 0.6), [0.5, 0.0, 0.5, 1.0], "left");
    assert_close(at(0.5, 0.9), LINEN, "above");
    // The seam on the right: just above is 360°, padded with the last color.
    assert_close(at(0.8, 0.6001), LINEN, "above the seam");
    assert_close(at(0.8, 0.5999), SLATE, "below the seam");
}

#[test]
fn transforms_fold_into_the_layer_and_the_gradient() {
    let font = colr_font();
    // A translation of the second layer by (125, 125) units.
    let (_, layers, _) = flatten(&font, 109, &[]);
    assert_eq!(layers[1].transform, [1.0, 0.0, 0.0, 1.0, 0.125, 0.125]);
    // A half-size layer moved by (166.5, 333.5) units, and a layer whose
    // x grows by 0.6 of its y, moved left by 300 units.
    for (id, expected) in [
        (120, [0.5, 0.0, 0.0, 0.5, 0.1665, 0.3335]),
        (112, [1.0, 0.0, 0.6, 1.0, -0.3, 0.0]),
    ] {
        let (_, layers, _) = flatten(&font, id, &[]);
        assert_near(
            &layers[1].transform,
            &expected,
            1e-5,
            &format!("glyph {id}"),
        );
    }

    // The same gradient in glyph 6, then moved by (120, 120) units, then
    // turned by 10° counter-clockwise.
    let (data, base, _) = flatten(&font, 205, &[]);
    let base_blob = gradient(&data, base[0].fill).blob;
    let (sin, cos) = 10f32.to_radians().sin_cos();
    for (id, map) in [
        (
            206,
            &(|[x, y]: [f32; 2]| [x + 0.12, y + 0.12]) as &dyn Fn([f32; 2]) -> [f32; 2],
        ),
        (207, &|[x, y]: [f32; 2]| {
            [cos * x - sin * y, sin * x + cos * y]
        }),
    ] {
        let (data, layers, _) = flatten(&font, id, &[]);
        assert_eq!(layers[0].transform, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let blob = gradient(&data, layers[0].fill).blob;
        for em in [[0.3, 0.4], [0.5, 0.5], [0.62, 0.21]] {
            assert_close(
                reference::paint(blob, map(em), WHITE),
                reference::paint(base_blob, em, WHITE),
                &format!("glyph {id} at {em:?}"),
            );
        }
    }
}

#[test]
fn nested_clip_glyphs_clip_by_the_innermost() {
    let font = colr_font();
    // Glyph 6 filled inside a clip by glyph 7.
    let (data, layers, approximation) = flatten(&font, 205, &[]);
    assert_eq!(layers.len(), 1);
    assert_eq!(outline_words(&data, layers[0].glyph), own_outline(&font, 6));
    assert_eq!(approximation, Some("nested clip glyphs"));
}

#[test]
fn composite_modes_draw_as_source_over_but_dest_and_clear_draw_nothing() {
    let font = colr_font();
    // A backdrop and a source under each mode.
    let (_, dest, approximation) = flatten(&font, 122, &[]);
    assert_eq!((dest.len(), approximation), (2, None));
    let (_, clear, approximation) = flatten(&font, 120, &[]);
    assert_eq!(clear.len(), 2);
    assert_eq!(
        approximation,
        Some("a composite mode other than source-over")
    );
    // Destination over: drawn on top instead of below.
    let (_, dest_over, approximation) = flatten(&font, 109, &[]);
    assert_eq!(dest_over.len(), 2);
    assert_eq!(
        approximation,
        Some("a composite mode other than source-over")
    );
}

#[test]
fn the_foreground_entry_takes_the_text_color() {
    let font = colr_font();
    let (_, layers, _) = flatten(&font, 154, &[]);
    assert_eq!(layers[0].fill, Fill::Foreground(1.0));
    let (_, layers, _) = flatten(&font, 155, &[]);
    let Fill::Foreground(alpha) = layers[0].fill else {
        panic!("{:?}", layers[0].fill);
    };
    assert!((alpha - 0.3).abs() < 1e-3);

    // Orange, the text color at 0.5 and orange again, from 100 to 900 units.
    let (data, layers, _) = flatten(&font, 148, &[]);
    let read = gradient(&data, layers[0].fill);
    let blob = read.blob;
    assert_eq!(read.mask, 0b010);
    assert_eq!(read.stops[1], (0.5, [0.0, 0.0, 0.0, 1.0]));
    // Half-transparent blue text: the middle is blue, everything fades.
    let text = [0.0, 0.0, 0.5, 0.5];
    assert_close(reference::paint(blob, [0.5, 0.5], text), text, "middle");
    assert_close(
        reference::paint(blob, [0.1, 0.5], text),
        [0.5, 0.188131, 0.0, 0.5],
        "start",
    );
}

#[test]
fn layer_outlines_are_shared_between_glyphs() {
    let font = colr_font();
    let (mut builder, mut data, mut layers) = (OutlineBuilder::new(), GlyphData::new(), Vec::new());
    let mut clips = HashMap::new();
    for id in [90, 91] {
        let before = data.words().len();
        prepare_color(
            &font,
            GlyphId::new(id),
            &[],
            &mut clips,
            &mut builder,
            &mut data,
            &mut layers,
        )
        .unwrap();
        let added = data.words().len() - before;
        if id == 91 {
            // Only the paint blob: 3 stops.
            assert_eq!(added, PAINT_HEADER_WORDS + 3 * PAINT_STOP_WORDS);
        }
    }
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].glyph, layers[1].glyph);
    assert_eq!(clips.len(), 1);
}

#[test]
fn a_variable_color_glyph_changes_with_the_coordinates() {
    let font = FontRef::new(font_test_data::COLRV0V1_VARIABLE).unwrap();
    let alpha = |layers: &[ColorLayer]| match layers[0].fill {
        Fill::Color(color) => color[3],
        fill => panic!("{fill:?}"),
    };
    let (_, default, _) = flatten(&font, 177, &[]);
    assert_eq!(alpha(&default), 1.0);
    let location = font.axes().location([("APH1", -0.7)]);
    let (_, varied, _) = flatten(&font, 177, location.coords());
    assert!((alpha(&varied) - 0.3).abs() < 1e-3);
}

#[test]
fn a_paint_cycle_is_an_error_that_leaves_the_layers_alone() {
    let font = FontRef::new(font_test_data::COLRV0V1_VARIABLE).unwrap();
    let glyph = font.charmap().map('\u{f1100}').unwrap();
    let (mut builder, mut data) = (OutlineBuilder::new(), GlyphData::new());
    let earlier = ColorLayer {
        glyph: data.unit_square(),
        transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        fill: Fill::Foreground(1.0),
    };
    let mut layers = vec![earlier];
    let result = prepare_color(
        &font,
        glyph,
        &[],
        &mut HashMap::new(),
        &mut builder,
        &mut data,
        &mut layers,
    );
    assert!(matches!(result, Err(GlyphError::Paint(_))), "{result:?}");
    assert_eq!(layers, [earlier]);
}

#[test]
fn a_glyph_without_colr_data_is_left_to_the_outline() {
    let (_, font, _) = &test_fonts()[0];
    let glyph = font.charmap().map('A').unwrap();
    let mut layers = Vec::new();
    let result = prepare_color(
        font,
        glyph,
        &[],
        &mut HashMap::new(),
        &mut OutlineBuilder::new(),
        &mut GlyphData::new(),
        &mut layers,
    );
    assert_eq!(result.unwrap(), None);
    assert!(layers.is_empty());
}

#[test]
fn layers_beyond_the_limit_are_dropped() {
    let (_, layers, approximation) = painted(|painter| {
        for _ in 0..MAX_LAYERS + 10 {
            painter.fill_glyph(GlyphId::new(2), None, SOLID);
        }
    });
    assert_eq!(layers.len(), MAX_LAYERS);
    assert_eq!(approximation, Some("more layers than the limit"));
}

#[test]
fn stops_beyond_the_limit_are_dropped() {
    let stops: Vec<ColorStop> = (0..MAX_STOPS + 8)
        .map(|index| ColorStop {
            offset: index as f32 / (MAX_STOPS + 7) as f32,
            palette_index: (index % 4) as u16,
            alpha: 1.0,
        })
        .collect();
    let (data, layers, approximation) = painted(|painter| {
        let brush = Brush::LinearGradient {
            p0: Point::new(0.0, 0.0),
            p1: Point::new(1000.0, 0.0),
            color_stops: &stops,
            extend: Extend::Pad,
        };
        painter.fill_glyph(GlyphId::new(2), None, brush);
    });
    let kept = gradient(&data, layers[0].fill).stops;
    assert_eq!(kept.len(), MAX_STOPS);
    assert_eq!(kept[MAX_STOPS - 1].0, stops[MAX_STOPS - 1].offset);
    assert_eq!(approximation, Some("more gradient stops than the limit"));
}

#[test]
fn alphas_outside_zero_to_one_or_nan_are_clamped() {
    let alphas = [f32::NAN, -0.5, 0.25, 1.5];
    let clamped = [0.0, 0.0, 0.25, 1.0];
    let stops = alphas.map(|alpha| ColorStop {
        offset: 0.5,
        palette_index: 0,
        alpha,
    });
    let (data, layers, _) = painted(|painter| {
        for alpha in alphas {
            for palette_index in [0, FOREGROUND] {
                let brush = Brush::Solid {
                    palette_index,
                    alpha,
                };
                painter.fill_glyph(GlyphId::new(2), None, brush);
            }
        }
        let brush = Brush::LinearGradient {
            p0: Point::new(0.0, 0.0),
            p1: Point::new(1000.0, 0.0),
            color_stops: &stops,
            extend: Extend::Pad,
        };
        painter.fill_glyph(GlyphId::new(2), None, brush);
    });
    assert_eq!(layers.len(), 2 * alphas.len() + 1);
    for (pair, alpha) in layers.chunks(2).zip(clamped) {
        assert_eq!(pair[0].fill, Fill::Color([1.0, 0.0, 0.0, alpha]));
        assert_eq!(pair[1].fill, Fill::Foreground(alpha));
    }
    let kept = gradient(&data, layers[2 * alphas.len()].fill).stops;
    let kept: Vec<f32> = kept.iter().map(|(_, color)| color[3]).collect();
    assert_eq!(kept, clamped);
}

#[test]
fn a_singular_transform_or_a_missing_palette_entry_drops_the_layer() {
    let stops = [0, 500].map(|palette_index| ColorStop {
        offset: f32::from(palette_index.min(1)),
        palette_index,
        alpha: 1.0,
    });
    let flat = Transform {
        yy: 0.0,
        ..Transform::IDENTITY
    };
    let (_, layers, _) = painted(|painter| {
        painter.push_transform(flat);
        painter.fill_glyph(GlyphId::new(2), None, SOLID);
        painter.pop_transform();
        let gradient = Brush::RadialGradient {
            c0: Point::new(0.0, 0.0),
            r0: 0.0,
            c1: Point::new(0.0, 0.0),
            r1: 100.0,
            color_stops: &stops[..1],
            extend: Extend::Pad,
        };
        // A flat brush transform, an entry beyond palette 0, in a solid
        // fill and in a gradient.
        painter.fill_glyph(GlyphId::new(2), Some(flat), gradient);
        let missing = Brush::Solid {
            palette_index: 500,
            alpha: 1.0,
        };
        painter.fill_glyph(GlyphId::new(2), None, missing);
        let missing_stop = Brush::RadialGradient {
            c0: Point::new(0.0, 0.0),
            r0: 0.0,
            c1: Point::new(0.0, 0.0),
            r1: 100.0,
            color_stops: &stops,
            extend: Extend::Pad,
        };
        painter.fill_glyph(GlyphId::new(2), None, missing_stop);
    });
    // The one-stop gradient is solid, so its flat brush transform does not
    // matter.
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].fill, Fill::Color(RED));
}

#[test]
fn a_fill_clipped_by_a_box_alone_fills_the_box() {
    let clip_box = BoundingBox {
        x_min: 100.0,
        y_min: 200.0,
        x_max: 600.0,
        y_max: 700.0,
    };
    let (data, layers, approximation) = painted(|painter| {
        painter.fill(SOLID);
        painter.push_clip_box(clip_box);
        painter.fill(SOLID);
        painter.pop_clip();
    });
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].glyph, data.unit_square());
    assert_eq!(layers[0].transform, [0.5, 0.0, 0.0, 0.5, 0.1, 0.2]);
    assert_eq!(approximation, Some("a fill without a clip glyph or box"));
}

#[test]
fn stop_values_out_of_range_still_make_a_valid_paint() {
    // Offsets below 0, not a number and above 1; alphas not a number,
    // infinite and negative.
    let stops = [
        (-0.5, f32::NAN),
        (f32::NAN, f32::INFINITY),
        (0.5, -1.0),
        (1.5, 0.5),
    ]
    .map(|(offset, alpha)| ColorStop {
        offset,
        palette_index: 0,
        alpha,
    });
    let (data, layers, _) = painted(|painter| {
        let brush = Brush::LinearGradient {
            p0: Point::new(0.0, 0.0),
            p1: Point::new(1000.0, 0.0),
            color_stops: &stops,
            extend: Extend::Pad,
        };
        painter.fill_glyph(GlyphId::new(2), None, brush);
    });
    let kept = gradient(&data, layers[0].fill).stops;
    let offsets: Vec<f32> = kept.iter().map(|(offset, _)| *offset).collect();
    let alphas: Vec<f32> = kept.iter().map(|(_, color)| color[3]).collect();
    assert_eq!(offsets, [0.0, 0.0, 0.5, 1.0]);
    assert_eq!(alphas, [0.0, 1.0, 0.0, 0.5]);
}

#[test]
fn degenerate_gradients_draw_what_they_define_and_broken_ones_nothing() {
    let stops = [0, 1].map(|index| ColorStop {
        offset: f32::from(index),
        palette_index: index,
        alpha: 1.0,
    });
    let center = Point::new(500.0, 500.0);
    let radial = |r0: f32, r1: f32| Brush::RadialGradient {
        c0: center,
        r0,
        c1: center,
        r1,
        color_stops: &stops,
        extend: Extend::Pad,
    };
    let sweep = |start_angle: f32, end_angle: f32| Brush::SweepGradient {
        c0: center,
        start_angle,
        end_angle,
        color_stops: &stops,
        extend: Extend::Pad,
    };
    let linear = |p1: Point<f32>| Brush::LinearGradient {
        p0: center,
        p1,
        color_stops: &stops,
        extend: Extend::Pad,
    };

    // Identical circles, a negative start radius, and a sweep of no width.
    let (data, layers, _) = painted(|painter| {
        for brush in [
            radial(200.0, 200.0),
            radial(-100.0, 300.0),
            sweep(90.0, 90.0),
        ] {
            painter.fill_glyph(GlyphId::new(2), None, brush);
        }
    });
    let [identical, negative, edge] =
        [0, 1, 2].map(|index| gradient(&data, layers[index].fill).blob);
    let at = |blob: &[u32], x: f32, y: f32| reference::paint(blob, [x, y], WHITE);
    for (x, y) in [(0.5, 0.5), (0.6, 0.5), (0.9, 0.9)] {
        assert_eq!(
            at(identical, x, y),
            [0.0; 4],
            "identical circles at {x}, {y}"
        );
    }
    // The radius is 0 a quarter of the way along, so that circle is the center.
    assert_close(
        at(negative, 0.5, 0.5),
        [0, 1, 2, 3].map(|channel| RED[channel] * 0.75 + ORANGE[channel] * 0.25),
        "the center",
    );
    assert_close(at(negative, 0.6, 0.5), mix(RED, ORANGE), "0.1 em out");
    // Clockwise from the x axis: up to 90° (down) the first color, past it the last.
    assert_close(at(edge, 0.6, 0.45), RED, "below right");
    assert_close(at(edge, 0.4, 0.5), ORANGE, "left");
    assert_close(at(edge, 0.5, 0.6), ORANGE, "above");

    // A solid fill appends no paint blob: the reference for "nothing added".
    let (solid, ..) = painted(|painter| painter.fill_glyph(GlyphId::new(2), None, SOLID));
    let flat = Transform {
        xx: 0.0,
        ..Transform::IDENTITY
    };
    for (name, transform, brush) in [
        ("a line of no length", None, linear(center)),
        (
            "an infinite end point",
            None,
            linear(Point::new(f32::INFINITY, 0.0)),
        ),
        ("a radius that is not a number", None, radial(0.0, f32::NAN)),
        ("an angle that is not a number", None, sweep(f32::NAN, 90.0)),
        ("a flat brush transform", Some(flat), radial(0.0, 300.0)),
    ] {
        let (data, layers, _) =
            painted(|painter| painter.fill_glyph(GlyphId::new(2), transform, brush));
        assert!(layers.is_empty(), "{name}: {layers:?}");
        assert_eq!(data.words().len(), solid.words().len(), "{name}");
    }
}

#[test]
fn an_empty_clip_glyph_leaves_its_layer_out_and_a_missing_one_ends_the_glyph() {
    let (_, layers, _, error) = painted_or_failed(|painter| {
        // Glyph 1 is empty; the font has 221 glyphs.
        painter.fill_glyph(GlyphId::new(1), None, SOLID);
        painter.fill_glyph(GlyphId::new(2), None, SOLID);
        painter.fill_glyph(GlyphId::new(60_000), None, SOLID);
        painter.fill_glyph(GlyphId::new(3), None, SOLID);
    });
    assert_eq!(layers.len(), 1);
    assert!(matches!(error, Some(GlyphError::Font(_))), "{error:?}");
}

#[test]
fn every_color_glyph_of_the_variable_font_stays_in_range_at_extreme_coordinates() {
    let font = FontRef::new(font_test_data::COLRV0V1_VARIABLE).unwrap();
    let glyphs = u32::from(font.maxp().unwrap().num_glyphs());
    for bits in [i16::MIN, -1 << 14, 1 << 14, i16::MAX] {
        let coords = vec![NormalizedCoord::from_bits(bits); font.axes().len()];
        let (mut builder, mut data) = (OutlineBuilder::new(), GlyphData::new());
        let mut clips = HashMap::new();
        let mut flattened = 0;
        for id in 0..glyphs {
            let mut layers = Vec::new();
            let glyph = GlyphId::new(id);
            let colored = prepare_color(
                &font,
                glyph,
                &coords,
                &mut clips,
                &mut builder,
                &mut data,
                &mut layers,
            );
            match colored {
                Ok(colored) => flattened += usize::from(colored.is_some()),
                // The paint cycle.
                Err(GlyphError::Paint(_)) => continue,
                Err(error) => panic!("glyph {id} at {bits}: {error}"),
            }
            let in_range = |value: &f32| (0.0..=1.0).contains(value);
            for layer in &layers {
                let what = format!("glyph {id} at {bits}: {layer:?}");
                assert!(
                    layer.transform.iter().all(|value| value.is_finite()),
                    "{what}"
                );
                match layer.fill {
                    Fill::Color(color) => assert!(color.iter().all(in_range), "{what}"),
                    Fill::Foreground(alpha) => assert!(in_range(&alpha), "{what}"),
                    Fill::Paint(offset) => {
                        let blob = data.blob(offset);
                        for em in [[0.0, 0.0], [0.5, 0.5], [-3.0, 7.0], [1e6, -1e6]] {
                            let color = reference::paint(blob, em, [0.2, 0.4, 0.6, 0.8]);
                            assert!(color.iter().all(in_range), "{what} at {em:?}");
                        }
                    }
                }
            }
        }
        assert!(flattened > 190, "{flattened} color glyphs at {bits}");
    }
}
