//! Flattens COLR color glyphs into layers.
//!
//! A COLR glyph is a graph of paints: fills, clips, transforms and composite
//! modes. The shader draws only a list of layers, each an outline with a
//! transform and a fill. [`prepare_color`] walks the graph with skrifa and
//! makes the list. What does not fit is approximated, see
//! [`ColorGlyph::approximation`].
//!
//! | File | What it does |
//! | --- | --- |
//! | `flatten` | receives the paints from skrifa and makes the layers |
//! | `gradient` | turns a gradient into the shape that a paint blob holds |

mod flatten;
mod gradient;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    color::Transform,
    instance::{LocationRef, NormalizedCoord},
};

use super::{GlyphData, GlyphError, OutlineBuilder, font::units_per_em};
use flatten::{Flattener, Target};

/// The most layers a color glyph keeps. Further layers are dropped.
const MAX_LAYERS: usize = 256;

/// The largest absolute coefficient or offset of the transform of a layer
/// into the em space of its glyph.
///
/// A layer with a larger one is dropped, so that no font can scale a layer
/// out of range.
const MAX_LAYER_TRANSFORM: f32 = 256.0;

/// A color glyph that [`prepare_color`] flattened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColorGlyph {
    /// The first thing that could not be flattened exactly and was drawn
    /// approximately, for a warning.
    pub(crate) approximation: Option<&'static str>,
}

/// One layer of a color glyph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColorLayer {
    /// The outline blob that is filled: that of a glyph, or the unit square.
    pub(crate) glyph: u32,
    /// The affine from the em space of the outline to that of the color
    /// glyph: the images of the x and y axes, then of the origin
    /// (`[xx, yx, xy, yy, dx, dy]`).
    pub(crate) transform: [f32; 6],
    /// What the outline is filled with.
    pub(crate) fill: Fill,
}

/// What a [`ColorLayer`] is filled with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fill {
    /// A solid color, linear RGBA with straight alpha.
    Color([f32; 4]),
    /// The color of the text, with this alpha multiplied in.
    Foreground(f32),
    /// A gradient: the offset of its paint blob.
    Paint(u32),
}

/// Flattens a COLR glyph and appends its layers to `layers`, bottom first.
///
/// Returns `None`, with `layers` untouched, when the glyph has no COLR data.
///
/// `clips` holds the outlines of layers prepared so far, by glyph id. It
/// belongs to one font at one set of coordinates. New outlines are prepared
/// into `data` and added to it.
///
/// # Approximations
///
/// These are named by [`ColorGlyph::approximation`]:
///
/// - Composite modes other than source-over draw as source-over. `Clear`
///   draws nothing.
/// - Of nested clip glyphs only the innermost clips.
/// - A clip box clips nothing. If it is the only clip, the fill fills the box.
/// - A fill without any clip is left out.
/// - Layers beyond [`MAX_LAYERS`] and gradient stops beyond
///   [`MAX_STOPS`](super::format::MAX_STOPS) are dropped.
///
/// Broken parts are left out silently: a layer with a singular transform, or
/// one beyond [`MAX_LAYER_TRANSFORM`], and a fill with a color that palette 0
/// does not have.
///
/// # Errors
/// If skrifa cannot paint the glyph (malformed data, or beyond its depth or
/// node limits), or the outline of a layer cannot be prepared. `layers` is
/// left as it was.
pub(crate) fn prepare_color(
    font: &FontRef,
    glyph: GlyphId,
    coords: &[NormalizedCoord],
    clips: &mut HashMap<u32, Option<u32>>,
    builder: &mut OutlineBuilder,
    data: &mut GlyphData,
    layers: &mut Vec<ColorLayer>,
) -> Result<Option<ColorGlyph>, GlyphError> {
    let Some(color_glyph) = font.color_glyphs().get(glyph) else {
        return Ok(None);
    };
    let em_per_unit = 1.0 / f32::from(units_per_em(font)?);
    let palettes = font.color_palettes();
    let palette = palettes.get(0);
    let palette = palette.as_ref().map_or(&[][..], |palette| palette.colors());
    let start = layers.len();
    let target = Target {
        outlines: clips,
        builder,
        data,
        layers,
    };
    let mut flattener = Flattener::new(font, coords, palette, em_per_unit, target);
    let painted = color_glyph.paint(LocationRef::new(coords), &mut flattener);
    let approximation = flattener.approximation;
    if let Some(error) = painted.err().map(GlyphError::Paint).or(flattener.error) {
        layers.truncate(start);
        return Err(error);
    }
    Ok(Some(ColorGlyph { approximation }))
}

/// The inverse of an affine, or `None` if it is singular or not finite.
fn inverse(transform: Transform) -> Option<Transform> {
    let Transform {
        xx,
        yx,
        xy,
        yy,
        dx,
        dy,
    } = transform;
    let determinant = xx * yy - xy * yx;
    let inverse = Transform {
        xx: yy / determinant,
        yx: -yx / determinant,
        xy: -xy / determinant,
        yy: xx / determinant,
        dx: (xy * dy - yy * dx) / determinant,
        dy: (yx * dx - xx * dy) / determinant,
    };
    (determinant != 0.0 && inverse.elements().iter().all(|value| value.is_finite()))
        .then_some(inverse)
}
