//! Border images: the nine areas that an image is cut into and where they go,
//! as Chromium places them.
//!
//! `border-image-slice` cuts the image into three rows and three columns.
//! `border-image-width` cuts the area around the box the same way. Each part of
//! the image then fills its part of the area. Those in the middle row or column
//! can be tiled.

use std::sync::Arc;

use super::{
    Gradient, GradientLine, Paint, Tiling,
    geometry::{Sides, inset, pixels, scaled, snap},
};
use crate::{
    Rect,
    css::values::{
        BorderImageFill, BorderImageOutset, BorderImageSlice, BorderImageWidth, RepeatStyle, Slice,
    },
    limits::MAX_LENGTH,
    style::ComputedStyle,
};

/// An image to cut into the areas of a border.
pub(super) struct Source {
    pub(super) kind: SourceKind,
    /// The width and height of the image, in its own pixels.
    pub(super) size: [f32; 2],
}

/// What a [`Source`] is, which decides what its own pixels are.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum SourceKind {
    /// A file. As Chromium paints files, a tile that may repeat shows whole
    /// pixels of it.
    File,
    /// A gradient. Its own pixels are those of the document.
    Gradient,
}

/// One of the nine areas of a border image, in pixels.
pub(super) struct Piece {
    /// What it covers.
    pub(super) rect: Rect,
    /// The part of the image that a tile shows, in pixels of the image.
    pub(super) source: Rect,
    pub(super) tiling: Tiling,
}

/// One side of a border image.
#[derive(Clone, Copy)]
struct Side {
    /// How far in the image is cut, in pixels of the image.
    slice: f32,
    /// How wide the area along this side is, in pixels.
    width: f32,
}

impl Side {
    /// How many pixels a pixel of the image takes in the area along this side.
    /// `None` if that area does not paint.
    fn scale(self) -> Option<f32> {
        let scale = self.width / self.slice;
        (self.slice > 0.0 && self.width > 0.0 && scale.is_finite()).then_some(scale)
    }
}

/// The area that the border image of `style` covers, in pixels. `border_box` is
/// in CSS px, and `borders` are the border widths in pixels.
pub(super) fn covered_area(
    style: &ComputedStyle,
    border_box: Rect,
    borders: Sides<f32>,
    scale: f32,
) -> Rect {
    let outward = outsets(style, borders, scale).map(|outset| -outset);
    snap(inset(scaled(border_box, scale), outward), 1.0)
}

/// How far the border image of `style` reaches out of the border box, in
/// pixels.
pub(super) fn outsets(style: &ComputedStyle, borders: Sides<f32>, scale: f32) -> Sides<f32> {
    let outsets = &style.rare.border_image_outset;
    std::array::from_fn(|side| match &outsets[side] {
        BorderImageOutset::Number(number) => (number * borders[side]).min(MAX_LENGTH),
        BorderImageOutset::Length(length) => pixels(length, 0.0, scale).max(0.0),
    })
}

/// The areas of the border image of `style` that paint, row by row. `area` is
/// what the image covers, and `borders` are the border widths in pixels.
pub(super) fn pieces(
    style: &ComputedStyle,
    source: &Source,
    area: Rect,
    borders: Sides<f32>,
    scale: f32,
) -> Vec<Piece> {
    let cut = Cut::new(style, source, area, borders, scale);
    let mut pieces = Vec::new();
    for row in 0..3 {
        for column in 0..3 {
            pieces.extend(cut.piece(style, source, row, column));
        }
    }
    pieces
}

/// A border image cut into three rows and three columns.
struct Cut {
    sides: Sides<Side>,
    rows: [Band; 3],
    columns: [Band; 3],
    /// Pixels per pixel of the image, where no side decides about it.
    image_scale: f32,
}

/// One row or column of a border image.
#[derive(Clone, Copy)]
struct Band {
    /// Where it is in the area, in pixels.
    start: f32,
    length: f32,
    /// What part of the image it shows, in pixels of the image.
    source: SourceSpan,
}

/// A part of the image along one axis, in pixels of the image.
#[derive(Clone, Copy)]
struct SourceSpan {
    start: f32,
    length: f32,
}

impl Cut {
    fn new(
        style: &ComputedStyle,
        source: &Source,
        area: Rect,
        borders: Sides<f32>,
        scale: f32,
    ) -> Cut {
        // A number in `border-image-slice` is a pixel of a file, but a CSS px
        // of a gradient.
        let (slice_scale, image_scale) = match source.kind {
            SourceKind::File => (1.0, scale),
            SourceKind::Gradient => (scale, 1.0),
        };
        let slices = &style.rare.border_image_slice.sides;
        let widths = &style.rare.border_image_width;
        let mut sides = std::array::from_fn(|side| {
            // The top and bottom are cut along y, the others along x.
            let (natural, extent) = match side {
                0 | 2 => (source.size[1], area.height),
                _ => (source.size[0], area.width),
            };
            let slice = match slices[side] {
                Slice::Number(number) => number.round() * slice_scale,
                Slice::Percentage(fraction) => fraction * natural,
            }
            .min(natural);
            let width = match &widths[side] {
                BorderImageWidth::Number(number) => number * borders[side],
                BorderImageWidth::Auto => slice * image_scale,
                BorderImageWidth::LengthPercentage(value) => pixels(value, extent, scale),
            }
            .clamp(0.0, MAX_LENGTH)
            .floor();
            Side { slice, width }
        });
        fit_widths(&mut sides, area);
        let [top, right, bottom, left] = sides;
        Cut {
            sides,
            rows: bands(area.y, area.height, source.size[1], top, bottom),
            columns: bands(area.x, area.width, source.size[0], left, right),
            image_scale,
        }
    }

    /// The area in `row` and `column`, if it paints.
    fn piece(
        &self,
        style: &ComputedStyle,
        source: &Source,
        row: usize,
        column: usize,
    ) -> Option<Piece> {
        let BorderImageSlice { fill, .. } = style.rare.border_image_slice;
        let is_middle = row == 1 && column == 1;
        let (across, down) = (self.columns[column], self.rows[row]);
        let has_area = [
            across.length,
            down.length,
            across.source.length,
            down.source.length,
        ]
        .iter()
        .all(|&length| length > 0.0);
        if !self.sides_paint(row, column) || !has_area || (is_middle && !fill) {
            return None;
        }

        let repeat = style.rare.border_image_repeat;
        let (scale_x, scale_y) = self.tile_scales(row, column);
        let mut tiles_x = match column {
            1 => across.tiles(scale_x, repeat.x)?,
            _ => across.stretched(),
        };
        let mut tiles_y = match row {
            1 => down.tiles(scale_y, repeat.y)?,
            _ => down.stretched(),
        };
        let (mut source_x, mut source_y) = (across.source, down.source);
        let is_tiled = |fill| matches!(fill, BorderImageFill::Tiles(_));
        if source.kind == SourceKind::File
            && ((column == 1 && is_tiled(repeat.x)) || (row == 1 && is_tiled(repeat.y)))
        {
            source_x = tiles_x.show_whole_pixels(source_x, source.size[0]);
            source_y = tiles_y.show_whole_pixels(source_y, source.size[1]);
            let places = [tiles_x.start, tiles_x.length, tiles_y.start, tiles_y.length];
            if !places.iter().all(|place| place.is_finite()) {
                return None;
            }
        }
        Some(Piece {
            rect: Rect {
                x: across.start,
                y: down.start,
                width: across.length,
                height: down.length,
            },
            source: Rect {
                x: source_x.start,
                y: source_y.start,
                width: source_x.length,
                height: source_y.length,
            },
            tiling: Tiling {
                tile: Rect {
                    x: tiles_x.start,
                    y: tiles_y.start,
                    width: tiles_x.length,
                    height: tiles_y.length,
                },
                spacing: (tiles_x.spacing, tiles_y.spacing),
                repeat: (tiles_x.repeats, tiles_y.repeats),
            },
        })
    }

    /// Whether all sides that the area in `row` and `column` touches paint.
    fn sides_paint(&self, row: usize, column: usize) -> bool {
        let [top, right, bottom, left] = self.sides;
        [
            (row == 0).then_some(top),
            (column == 2).then_some(right),
            (row == 2).then_some(bottom),
            (column == 0).then_some(left),
        ]
        .iter()
        .flatten()
        .all(|side| side.scale().is_some())
    }

    /// How many pixels a pixel of the image takes along x and y in the tiles of
    /// the area in `row` and `column`. It is 1 along an axis that never tiles.
    fn tile_scales(&self, row: usize, column: usize) -> (f32, f32) {
        let [top, right, bottom, left] = self.sides;
        let either = |a: Side, b: Side| a.scale().or(b.scale()).unwrap_or(self.image_scale);
        match (row, column) {
            (0, _) => (either(top, top), 1.0),
            (2, _) => (either(bottom, bottom), 1.0),
            (_, 0) => (1.0, either(left, left)),
            (_, 2) => (1.0, either(right, right)),
            _ => (either(top, bottom), either(left, right)),
        }
    }
}

/// Reduces the widths of all sides by the same factor if those of opposite
/// sides do not fit in `area`.
fn fit_widths(sides: &mut Sides<Side>, area: Rect) {
    let [top, right, bottom, left] = *sides;
    let factor = (area.width / (left.width + right.width).max(1.0))
        .min(area.height / (top.width + bottom.width).max(1.0));
    if factor < 1.0 {
        for side in sides {
            side.width = (side.width * factor).floor();
        }
    }
}

/// The three rows or columns of an area that starts at `start` and is `length`
/// long, for an image of the length `natural`. `before` and `after` are the
/// sides at its two ends.
fn bands(start: f32, length: f32, natural: f32, before: Side, after: Side) -> [Band; 3] {
    let source = |start: f32, length: f32| SourceSpan { start, length };
    [
        Band {
            start,
            length: before.width,
            source: source(0.0, before.slice),
        },
        Band {
            start: start + before.width,
            length: length - before.width - after.width,
            source: source(before.slice, natural - before.slice - after.slice),
        },
        Band {
            start: start + length - after.width,
            length: after.width,
            source: source(natural - after.slice, after.slice),
        },
    ]
}

/// The tiles of an area along one axis, in pixels.
struct Tiles {
    start: f32,
    length: f32,
    spacing: f32,
    repeats: bool,
}

impl Band {
    /// One tile that fills the band.
    fn stretched(self) -> Tiles {
        Tiles {
            start: self.start,
            length: self.length,
            spacing: 0.0,
            repeats: false,
        }
    }

    /// The tiles that fill the band as `fill` says. `scale` is how many pixels a
    /// pixel of the image takes. `None` if not even one tile fits where tiles
    /// may not be cut.
    fn tiles(self, scale: f32, fill: BorderImageFill) -> Option<Tiles> {
        let Band { start, length, .. } = self;
        let tile = self.source.length * scale;
        if !tile.is_finite() || tile <= 0.0 {
            return None;
        }
        let BorderImageFill::Tiles(style) = fill else {
            return Some(self.stretched());
        };
        let count = length / tile;
        if !count.is_finite() {
            return None;
        }
        match style {
            RepeatStyle::Round => {
                let count = count.round().max(1.0);
                Some(Tiles {
                    start,
                    length: length / count,
                    spacing: 0.0,
                    repeats: count > 1.0,
                })
            }
            RepeatStyle::Space => {
                let count = count.floor();
                let spacing = (length - tile * count) / (count + 1.0);
                (count > 0.0).then_some(Tiles {
                    start: start + spacing,
                    length: tile,
                    spacing: spacing.max(0.0),
                    repeats: count > 1.0,
                })
            }
            RepeatStyle::Repeat | RepeatStyle::NoRepeat => Some(Tiles {
                start: start + (length - tile) * 0.5,
                length: tile,
                spacing: 0.0,
                repeats: length > tile,
            }),
        }
    }
}

impl Tiles {
    /// Makes tiles that show `source` of an image of the length `natural` show
    /// all pixels of the image that `source` touches. Returns which those are.
    ///
    /// The tiles grow to keep their scale, and `source` stays where it was.
    fn show_whole_pixels(&mut self, source: SourceSpan, natural: f32) -> SourceSpan {
        // A percentage of the image is off by its rounding.
        let slack = natural * 2.0 * f32::EPSILON;
        let first = (source.start + slack).floor().max(0.0);
        let end = (source.start + source.length - slack).ceil().min(natural);
        let whole = SourceSpan {
            start: first,
            length: (end - first).max(source.length),
        };
        let scale = self.length / source.length;
        self.start -= (source.start - first) * scale;
        self.length = whole.length * scale;
        whole
    }
}

/// The part `source` of `gradient`, stretched to the tile `tile`. `None` if the
/// result has numbers that cannot paint.
pub(super) fn gradient_part(gradient: &Gradient, source: Rect, tile: Rect) -> Option<Paint> {
    let (across, down) = (tile.width / source.width, tile.height / source.height);
    let place = |[x, y]: [f32; 2]| [(x - source.x) * across, (y - source.y) * down];
    let line = match gradient.line {
        GradientLine::Linear { start, end } => {
            // The offset is an affine function of the place. The new line goes
            // where that function grows fastest after the place is stretched.
            let (x, y) = (end[0] - start[0], end[1] - start[1]);
            let square = x * x + y * y;
            let (x, y) = (x / square / across, y / square / down);
            let square = x * x + y * y;
            let start = place(start);
            GradientLine::Linear {
                start,
                end: [start[0] + x / square, start[1] + y / square],
            }
        }
        GradientLine::Radial { center, radii } => GradientLine::Radial {
            center: place(center),
            radii: [radii[0] * across, radii[1] * down],
        },
    };
    let is_finite = |points: [[f32; 2]; 2]| points.concat().iter().all(|value| value.is_finite());
    let paints = match line {
        GradientLine::Linear { start, end } => is_finite([start, end]),
        GradientLine::Radial { center, radii } => {
            is_finite([center, radii]) && radii[0] > 0.0 && radii[1] > 0.0
        }
    };
    paints.then(|| {
        Paint::Gradient(Arc::new(Gradient {
            line,
            stops: gradient.stops.clone(),
        }))
    })
}
