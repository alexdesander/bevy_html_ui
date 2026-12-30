//! Turns glyph runs and rectangles into instances.

use glam::Vec2;
use parley::GlyphRun;

use super::{
    MAX_HINTED_SIZE,
    cache::{CachedGlyph, GlyphCache},
    records::GlyphInstance,
};
use crate::render::glyph::{ColorLayer, Fill, GlyphData};

/// Where the layout coordinates of a glyph run land in block space.
///
/// The point `start` of layout space lands on `origin`, and one unit of the
/// layout is `scale` units of block space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunPlacement {
    pub(crate) origin: Vec2,
    pub(crate) start: Vec2,
    pub(crate) scale: f32,
}

/// Appends the glyphs of `glyph_run`, placed by `placement`, to `instances`,
/// in block 0.
///
/// Plain glyphs take `color`. The layers of color glyphs that show the color
/// of the text take `layer_color`. Both are premultiplied. They differ in a
/// target that holds sRGB-encoded colors, where only `color` is encoded.
///
/// If `hinted`, outlines are hinted at the size of the run, unless it is above
/// [`MAX_HINTED_SIZE`].
#[inline]
pub(crate) fn push_run(
    instances: &mut Vec<GlyphInstance>,
    glyph_run: &GlyphRun<u32>,
    placement: RunPlacement,
    color: [f32; 4],
    layer_color: [f32; 4],
    hinted: bool,
    cache: &mut GlyphCache,
) {
    let run = glyph_run.run();
    let font = cache.font(run.font());
    let coords = cache.coords(run.normalized_coords().iter().map(|coord| coord.to_bits()));
    let font_size = run.font_size() * placement.scale;
    let embolden = run.synthesis().embolden();
    let ppem = if hinted { hinting_size(font_size) } else { 0 };
    let shear = run
        .synthesis()
        .skew()
        .map_or(0.0, |degrees| degrees.to_radians().tan());
    let x = Vec2::new(font_size, 0.0);
    let y = Vec2::new(font_size * shear, -font_size);
    for glyph in glyph_run.positioned_glyphs() {
        let Some(cached) = cache.glyph(font, coords, glyph.id, embolden, ppem) else {
            continue;
        };
        let position = Vec2::new(glyph.x, glyph.y) - placement.start;
        let origin = placement.origin + position * placement.scale;
        let plain = GlyphInstance::new(color, x.into(), y.into(), origin.into(), 0);
        match cached {
            CachedGlyph::Outline(offset) => instances.push(GlyphInstance {
                glyph: offset,
                ..plain
            }),
            // The colors are its own, and the alpha of the text fades them.
            CachedGlyph::Bitmap(offset) => instances.push(GlyphInstance {
                color: [layer_color[3]; 4],
                glyph: offset,
                flags: GlyphInstance::COLOR_LAYER,
                ..plain
            }),
            CachedGlyph::Layers { start, count } => {
                let layers = cache.layers(start, count).iter();
                instances
                    .extend(layers.map(|layer| layer_instance(layer, x, y, origin, layer_color)));
            }
        }
    }
}

/// The pixels per em at which an outline of `font_size` pixels is hinted: the
/// nearest whole size, or 0 (unhinted) if that is out of range.
///
/// The glyph is still drawn at its real size.
#[inline]
fn hinting_size(font_size: f32) -> u8 {
    let nearest = font_size.round();
    if (1.0..=f32::from(MAX_HINTED_SIZE)).contains(&nearest) {
        nearest as u8
    } else {
        0
    }
}

/// A layer of a color glyph whose em axes are `x` and `y` in block space and
/// whose em origin is `origin`. `text_color` is premultiplied.
#[inline]
fn layer_instance(
    layer: &ColorLayer,
    x: Vec2,
    y: Vec2,
    origin: Vec2,
    text_color: [f32; 4],
) -> GlyphInstance {
    let (color, paint) = match layer.fill {
        Fill::Color([red, green, blue, alpha]) => {
            let alpha = alpha * text_color[3];
            ([red * alpha, green * alpha, blue * alpha, alpha], 0)
        }
        Fill::Foreground(alpha) => (text_color.map(|channel| channel * alpha), 0),
        Fill::Paint(offset) => (text_color, offset),
    };
    let [xx, yx, xy, yy, dx, dy] = layer.transform;
    GlyphInstance {
        paint,
        flags: GlyphInstance::COLOR_LAYER,
        ..GlyphInstance::new(
            color,
            (x * xx + y * yx).into(),
            (x * xy + y * yy).into(),
            (origin + x * dx + y * dy).into(),
            layer.glyph,
        )
    }
}

/// A solid rectangle, `[x, y, width, height]` in block space, in `color`,
/// premultiplied, in block 0.
///
/// It is the unit square, with its em y axis pointing up the rectangle.
pub(crate) fn rect_instance(
    color: [f32; 4],
    [x, y, width, height]: [f32; 4],
    data: &GlyphData,
) -> GlyphInstance {
    GlyphInstance::new(
        color,
        [width, 0.0],
        [0.0, -height],
        [x, y + height],
        data.unit_square(),
    )
}
