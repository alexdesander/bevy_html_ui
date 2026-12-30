//! Makes layers of the paints that skrifa reports.

use std::collections::HashMap;

use skrifa::{
    FontRef, GlyphId,
    color::{Brush, Color, ColorPainter, ColorStop, CompositeMode, Extend, Transform},
    instance::NormalizedCoord,
    raw::types::BoundingBox,
};

use super::{ColorLayer, Fill, MAX_LAYER_TRANSFORM, MAX_LAYERS, gradient::Gradient, inverse};
use crate::render::glyph::{
    GlyphData, GlyphError, OutlineBuilder,
    color_math::{saturate, srgb_to_linear},
    format::{MAX_STOPS, bounds},
    prepare_outline,
};

/// The CPAL palette entry that stands for the color of the text.
pub(super) const FOREGROUND: u16 = 0xFFFF;

/// How far, in em, a layer may reach out of a clip box before ignoring the
/// box counts as an approximation.
const CLIP_BOX_TOLERANCE: f32 = 1.0 / 1024.0;

/// Where a color glyph goes.
pub(super) struct Target<'a> {
    /// The outline blobs of layers prepared so far, by glyph id. `None` is an
    /// outline without ink.
    pub(super) outlines: &'a mut HashMap<u32, Option<u32>>,
    pub(super) builder: &'a mut OutlineBuilder,
    pub(super) data: &'a mut GlyphData,
    pub(super) layers: &'a mut Vec<ColorLayer>,
}

/// The [`ColorPainter`] behind [`prepare_color`](super::prepare_color).
///
/// Transforms are kept in em: translations, which come in font units, are
/// scaled as they arrive.
pub(super) struct Flattener<'a, 'f> {
    font: &'a FontRef<'f>,
    coords: &'a [NormalizedCoord],
    palette: Palette<'a>,
    em_per_unit: f32,
    target: Target<'a>,
    /// Where the layers of this glyph start in the layers of the target.
    start: usize,
    /// The transform stack, from the em space of the glyph. It is never empty.
    transforms: Vec<Transform>,
    clips: Vec<Clip>,
    composites: Vec<CompositeMode>,
    /// Scratch space for paint blobs.
    paint: Vec<u32>,
    /// The first thing that could not be flattened exactly.
    pub(super) approximation: Option<&'static str>,
    /// The first error. No layer is added after it.
    pub(super) error: Option<GlyphError>,
}

/// A clip on the clip stack.
#[derive(Clone, Copy)]
struct Clip {
    shape: ClipShape,
    /// The transform in force when the clip was pushed.
    transform: Transform,
}

#[derive(Clone, Copy)]
enum ClipShape {
    Glyph(GlyphId),
    Box(BoundingBox<f32>),
}

/// An outline blob and its transform into the em space of the color glyph.
#[derive(Clone, Copy)]
struct Shape {
    outline: u32,
    transform: Transform,
}

/// The colors of palette 0 of a font.
#[derive(Clone, Copy)]
pub(super) struct Palette<'a>(&'a [Color]);

/// A single color.
pub(super) enum Solid {
    /// Linear RGBA with straight alpha.
    Color([f32; 4]),
    /// The color of the text, with this alpha multiplied in.
    Foreground(f32),
}

impl Palette<'_> {
    /// The color of the entry `index` with `alpha` multiplied in, or `None`
    /// if there is no such entry.
    pub(super) fn color(self, index: u16, alpha: f32) -> Option<Solid> {
        let alpha = saturate(alpha);
        if index == FOREGROUND {
            return Some(Solid::Foreground(alpha));
        }
        let color = self.0.get(usize::from(index))?;
        Some(Solid::Color([
            srgb_to_linear(color.red),
            srgb_to_linear(color.green),
            srgb_to_linear(color.blue),
            f32::from(color.alpha) / 255.0 * alpha,
        ]))
    }

    /// The fill with such a color.
    fn fill(self, index: u16, alpha: f32) -> Option<Fill> {
        Some(match self.color(index, alpha)? {
            Solid::Color(color) => Fill::Color(color),
            Solid::Foreground(alpha) => Fill::Foreground(alpha),
        })
    }
}

impl ColorPainter for Flattener<'_, '_> {
    fn push_transform(&mut self, transform: Transform) {
        let top = self.top();
        self.transforms.push(top * self.in_em(transform));
    }

    fn pop_transform(&mut self) {
        if self.transforms.len() > 1 {
            self.transforms.pop();
        }
    }

    fn push_clip_glyph(&mut self, glyph: GlyphId) {
        self.push_clip(ClipShape::Glyph(glyph));
    }

    fn push_clip_box(&mut self, clip_box: BoundingBox<f32>) {
        self.push_clip(ClipShape::Box(clip_box));
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn fill(&mut self, brush: Brush<'_>) {
        // The innermost clip glyph, else the innermost clip box.
        let mut glyphs = self.clips.iter().rev().filter(|clip| clip.is_glyph());
        let Some(&clip) = glyphs.next().or(self.clips.last()) else {
            self.approximate("a fill without a clip glyph or box");
            return;
        };
        self.layer(clip, self.clip_glyph_count(), self.top(), brush);
    }

    fn fill_glyph(&mut self, glyph: GlyphId, brush_transform: Option<Transform>, brush: Brush<'_>) {
        let top = self.top();
        let clip = Clip {
            shape: ClipShape::Glyph(glyph),
            transform: top,
        };
        let brush_transform = brush_transform.map_or(top, |transform| top * self.in_em(transform));
        self.layer(clip, self.clip_glyph_count() + 1, brush_transform, brush);
    }

    fn push_layer(&mut self, composite_mode: CompositeMode) {
        if !matches!(composite_mode, CompositeMode::SrcOver | CompositeMode::Dest) {
            self.approximate("a composite mode other than source-over");
        }
        self.composites.push(composite_mode);
    }

    fn pop_layer(&mut self) {
        self.composites.pop();
    }
}

impl<'a, 'f> Flattener<'a, 'f> {
    /// A painter for one color glyph, whose layers go behind those that
    /// `target` holds.
    pub(super) fn new(
        font: &'a FontRef<'f>,
        coords: &'a [NormalizedCoord],
        palette: &'a [Color],
        em_per_unit: f32,
        target: Target<'a>,
    ) -> Self {
        Self {
            font,
            coords,
            palette: Palette(palette),
            em_per_unit,
            start: target.layers.len(),
            target,
            transforms: vec![Transform::IDENTITY],
            clips: Vec::new(),
            composites: Vec::new(),
            paint: Vec::new(),
            approximation: None,
            error: None,
        }
    }

    /// The transform in force.
    fn top(&self) -> Transform {
        *self.transforms.last().unwrap()
    }

    /// A transform in font units as a transform in em.
    fn in_em(&self, transform: Transform) -> Transform {
        Transform {
            dx: transform.dx * self.em_per_unit,
            dy: transform.dy * self.em_per_unit,
            ..transform
        }
    }

    fn push_clip(&mut self, shape: ClipShape) {
        self.clips.push(Clip {
            shape,
            transform: self.top(),
        });
    }

    fn clip_glyph_count(&self) -> usize {
        self.clips.iter().filter(|clip| clip.is_glyph()).count()
    }

    /// Notes that `what` is drawn approximately.
    fn approximate(&mut self, what: &'static str) {
        self.approximation.get_or_insert(what);
    }

    /// Adds a layer clipped by `clip` and filled with `brush`, unless there
    /// was an error before.
    ///
    /// `clip_glyphs` is the number of clip glyphs in force, and
    /// `brush_transform` maps the space of the brush to the em space of the
    /// glyph.
    fn layer(&mut self, clip: Clip, clip_glyphs: usize, brush_transform: Transform, brush: Brush) {
        if self.error.is_none()
            && let Err(error) = self.try_layer(clip, clip_glyphs, brush_transform, brush)
        {
            self.error = Some(error);
        }
    }

    fn try_layer(
        &mut self,
        clip: Clip,
        clip_glyphs: usize,
        brush_transform: Transform,
        brush: Brush,
    ) -> Result<(), GlyphError> {
        let hidden =
            |mode: &CompositeMode| matches!(mode, CompositeMode::Dest | CompositeMode::Clear);
        if self.composites.iter().any(hidden) {
            return Ok(());
        }
        if self.target.layers.len() - self.start == MAX_LAYERS {
            self.approximate("more layers than the limit");
            return Ok(());
        }
        if clip_glyphs > 1 {
            self.approximate("nested clip glyphs");
        }
        let Some(shape) = self.shape(clip)? else {
            return Ok(());
        };
        if !is_usable(shape.transform) {
            return Ok(());
        }
        if let Some(fill) = self.fill_with(brush, brush_transform, shape.transform)? {
            self.check_clip_boxes(shape);
            self.target.layers.push(ColorLayer {
                glyph: shape.outline,
                transform: shape.transform.elements(),
                fill,
            });
        }
        Ok(())
    }

    /// What a clip lets through, or `None` for a glyph without ink.
    fn shape(&mut self, clip: Clip) -> Result<Option<Shape>, GlyphError> {
        match clip.shape {
            ClipShape::Glyph(glyph) => Ok(self.outline(glyph)?.map(|outline| Shape {
                outline,
                transform: clip.transform,
            })),
            ClipShape::Box(clip_box) => {
                let scale = self.em_per_unit;
                let square_to_box = Transform {
                    xx: (clip_box.x_max - clip_box.x_min) * scale,
                    yx: 0.0,
                    xy: 0.0,
                    yy: (clip_box.y_max - clip_box.y_min) * scale,
                    dx: clip_box.x_min * scale,
                    dy: clip_box.y_min * scale,
                };
                Ok(Some(Shape {
                    outline: self.target.data.unit_square(),
                    transform: clip.transform * square_to_box,
                }))
            }
        }
    }

    /// The outline blob of a glyph, prepared the first time. `None` if it has
    /// no ink.
    fn outline(&mut self, glyph: GlyphId) -> Result<Option<u32>, GlyphError> {
        let target = &mut self.target;
        if let Some(&outline) = target.outlines.get(&glyph.to_u32()) {
            return Ok(outline);
        }
        let outline = prepare_outline(
            self.font,
            glyph,
            self.coords,
            None,
            0.0,
            target.builder,
            target.data,
        )?
        .map(|outline| outline.offset);
        target.outlines.insert(glyph.to_u32(), outline);
        Ok(outline)
    }

    /// The fill that `brush` gives an outline, or `None` to leave the layer
    /// out.
    ///
    /// Both transforms map to the em space of the glyph, `brush_transform`
    /// from the space of the brush and `outline_transform` from that of the
    /// outline.
    fn fill_with(
        &mut self,
        brush: Brush,
        brush_transform: Transform,
        outline_transform: Transform,
    ) -> Result<Option<Fill>, GlyphError> {
        let scale = self.em_per_unit;
        let (gradient, stops, extend) = match brush {
            Brush::Solid {
                palette_index,
                alpha,
            } => return Ok(self.palette.fill(palette_index, alpha)),
            Brush::LinearGradient {
                p0,
                p1,
                color_stops,
                extend,
            } => (Gradient::linear(p0, p1, scale), color_stops, extend),
            Brush::RadialGradient {
                c0,
                r0,
                c1,
                r1,
                color_stops,
                extend,
            } => (Gradient::radial(c0, r0, c1, r1, scale), color_stops, extend),
            Brush::SweepGradient {
                c0,
                start_angle,
                end_angle,
                color_stops,
                extend,
            } => (
                Gradient::sweep(c0, start_angle, end_angle, scale),
                color_stops,
                extend,
            ),
        };
        let to_brush = inverse(brush_transform).map(|inverse| inverse * outline_transform);
        self.gradient(&gradient, stops, extend, to_brush)
    }

    /// Appends the paint blob of a gradient. A single stop makes it a solid
    /// fill.
    ///
    /// `to_brush` maps the em space of the outline to the space of the brush,
    /// if the brush has an extent there.
    fn gradient(
        &mut self,
        gradient: &Gradient,
        stops: &[ColorStop],
        extend: Extend,
        to_brush: Option<Transform>,
    ) -> Result<Option<Fill>, GlyphError> {
        match stops {
            [] => return Ok(None),
            [stop] => return Ok(self.palette.fill(stop.palette_index, stop.alpha)),
            _ => {}
        }
        if stops.len() > MAX_STOPS {
            self.approximate("more gradient stops than the limit");
        }
        let Some(to_brush) = to_brush else {
            return Ok(None);
        };
        if !gradient.write(to_brush, stops, extend, self.palette, &mut self.paint) {
            return Ok(None);
        }
        let offset = self.target.data.push_paint(&self.paint)?;
        Ok(Some(Fill::Paint(offset)))
    }

    /// Notes an approximation when a layer reaches out of a clip box, which
    /// is ignored.
    fn check_clip_boxes(&mut self, shape: Shape) {
        let [min_x, min_y, max_x, max_y] = bounds(self.target.data.blob(shape.outline));
        let corners = [
            (min_x, min_y),
            (max_x, min_y),
            (min_x, max_y),
            (max_x, max_y),
        ]
        .map(|(x, y)| shape.transform.transform(x, y));
        let scale = self.em_per_unit;
        let reaches_out = |clip: &Clip| {
            let ClipShape::Box(clip_box) = clip.shape else {
                return false;
            };
            let Some(to_box) = inverse(clip.transform) else {
                return true;
            };
            corners.iter().any(|&(x, y)| {
                let (x, y) = to_box.transform(x, y);
                x < clip_box.x_min * scale - CLIP_BOX_TOLERANCE
                    || x > clip_box.x_max * scale + CLIP_BOX_TOLERANCE
                    || y < clip_box.y_min * scale - CLIP_BOX_TOLERANCE
                    || y > clip_box.y_max * scale + CLIP_BOX_TOLERANCE
            })
        };
        if self.clips.iter().any(reaches_out) {
            self.approximate("a clip box");
        }
    }
}

impl Clip {
    fn is_glyph(&self) -> bool {
        matches!(self.shape, ClipShape::Glyph(_))
    }
}

/// Whether a layer with this transform can be drawn: it has an extent and
/// stays in range.
fn is_usable(transform: Transform) -> bool {
    inverse(transform).is_some()
        && transform
            .elements()
            .iter()
            .all(|value| value.abs() <= MAX_LAYER_TRANSFORM)
}
