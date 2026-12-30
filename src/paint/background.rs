//! Backgrounds: where the tiles of each layer's image go, as Chromium places
//! and snaps them.
//!
//! Three areas matter for a layer: the one it paints (`background-clip`), the
//! one its image is placed in (`background-origin`), and the tile. Each axis
//! is on its own after the size of the tile is known.

use super::{
    Radii, Tiling,
    geometry::{FittedSizes, pixels, round},
    painted_box::{Area, PaintedBox, PaintedKind},
};
use crate::{
    Rect,
    css::values::{
        BackgroundRepeat, BackgroundSize, BoxArea, LengthPercentage, LengthPercentageAuto,
        RepeatStyle,
    },
    layout::layout_unit,
    style::ComputedStyle,
};

/// How far a place in an image may be from a whole pixel to count as on it.
const NEARLY_WHOLE: f32 = 1.0 / 16.0;

/// An image as it is placed: the shape that it paints, and its tiles.
pub(super) struct Placed {
    pub(super) rect: Rect,
    pub(super) radii: Radii,
    pub(super) tiling: Tiling,
    /// The size that the image is drawn at, in pixels.
    pub(super) size: (f32, f32),
}

/// One axis of a rectangle.
#[derive(Clone, Copy)]
pub(super) struct Extent {
    start: f32,
    length: f32,
}

impl Extent {
    /// Both axes of `rect`.
    pub(super) fn both_of(rect: Rect) -> [Extent; 2] {
        [
            Extent {
                start: rect.x,
                length: rect.width,
            },
            Extent {
                start: rect.y,
                length: rect.height,
            },
        ]
    }

    /// The rectangle with the axes `x` and `y`.
    pub(super) fn rect([x, y]: [Extent; 2]) -> Rect {
        Rect {
            x: x.start,
            y: y.start,
            width: x.length,
            height: y.length,
        }
    }

    fn end(self) -> f32 {
        self.start + self.length
    }

    pub(super) fn intersection(self, other: Extent) -> Extent {
        let start = self.start.max(other.start);
        Extent {
            start,
            length: (self.end().min(other.end()) - start).max(0.0),
        }
    }
}

impl PaintedBox {
    /// Places the image of the background layer `index` of `style`. `None` if
    /// none of it shows.
    ///
    /// `natural` is the size of the image in its own pixels. A gradient has
    /// none.
    pub(super) fn place_background(
        &self,
        style: &ComputedStyle,
        index: usize,
        natural: Option<(u32, u32)>,
    ) -> Option<Placed> {
        let natural = natural.map(|(width, height)| [width as f32, height as f32]);
        let natural_px = natural.map(|natural| natural.map(|side| layout_unit(side * self.scale)));
        if natural_px.is_some_and(|sides| sides.contains(&0.0)) {
            return None;
        }
        let clip = *style.rare.background_clip.layer(index);
        let clipped = self.clipped_to(clip);
        if clipped.rect.width <= 0.0 || clipped.rect.height <= 0.0 {
            return None;
        }

        let painted = self.background_area(style, clip);
        let origin = self.origin_area(*style.rare.background_origin.layer(index));
        let repeat = *style.rare.background_repeat.layer(index);
        let size = style.rare.background_size.layer(index);
        let tile = TileSize::of(size, repeat, &origin.area, natural_px, self.scale);

        let axis = |axis: usize, position: &LengthPercentage, repeat: RepeatStyle| {
            let areas = AxisAreas {
                painted: Extent::both_of(painted.exact)[axis],
                painted_snapped: Extent::both_of(painted.snapped)[axis],
                origin: Extent::both_of(origin.area.exact)[axis],
                origin_snapped: Extent::both_of(origin.area.snapped)[axis],
                offset: origin.area.start[axis] - painted.start[axis],
                space_offset: origin.space_start[axis] - painted.start[axis],
                scale: self.scale,
            };
            let tiles = areas.tiles(tile.rounded[axis], tile.exact[axis], position, repeat)?;
            Some(match natural {
                Some(natural) => tiles.of_file(natural[axis]),
                None => tiles,
            })
        };
        let x = axis(0, style.rare.background_position_x.layer(index), repeat.x)?;
        let y = axis(1, style.rare.background_position_y.layer(index), repeat.y)?;

        let [clip_x, clip_y] = Extent::both_of(clipped.rect);
        let shown = Extent::rect([x.shown.intersection(clip_x), y.shown.intersection(clip_y)]);
        if shown.width <= 0.0 || shown.height <= 0.0 {
            return None;
        }
        Some(Placed {
            // Round corners belong to the whole clip, not to what shows of it.
            rect: if clipped.radii.is_zero() {
                shown
            } else {
                clipped.rect
            },
            radii: clipped.radii,
            tiling: Tiling {
                tile: Extent::rect([x.tile, y.tile]),
                spacing: (x.spacing, y.spacing),
                repeat: (x.repeats, y.repeats),
            },
            size: (x.size, y.size),
        })
    }

    /// The area that an image with the `background-origin` `area` is placed
    /// in.
    fn origin_area(&self, area: BoxArea) -> OriginArea {
        let mut origin = self.area(self.origin, area);
        let mut space_start = origin.start;
        if self.kind == PaintedKind::Canvas {
            // As in Chromium, these are as if the root element were at (0, 0).
            let at_zero = Rect {
                x: 0.0,
                y: 0.0,
                ..self.origin
            };
            let at_zero = self.area(at_zero, area);
            origin.snapped = at_zero.snapped;
            space_start = at_zero.start;
        }
        OriginArea {
            area: origin,
            space_start,
        }
    }
}

/// The area that the image of a layer is placed in.
struct OriginArea {
    area: Area,
    /// Where the first tile of `background-repeat: space` starts.
    space_start: [f32; 2],
}

/// The size of the tiles of a layer, in pixels.
struct TileSize {
    /// The size after `background-repeat: round` changed it.
    rounded: [f32; 2],
    /// The size before that.
    exact: [f32; 2],
}

impl TileSize {
    /// The size of a tile that is placed in `origin`. `natural` is the size of
    /// the image in pixels of the document.
    fn of(
        size: &BackgroundSize,
        repeat: BackgroundRepeat,
        origin: &Area,
        natural: Option<[f32; 2]>,
        scale: f32,
    ) -> TileSize {
        let [across, down] = image_size(size, origin, natural, scale);
        // A side without a length shows nothing, whatever the other one is.
        if across <= 0.0 || down <= 0.0 {
            return TileSize {
                rounded: [0.0; 2],
                exact: [0.0; 2],
            };
        }
        let round_to_fit = |tile: f32, area: f32, repeat: RepeatStyle| {
            if repeat != RepeatStyle::Round {
                return tile;
            }
            layout_unit(area / round(area / tile).max(1.0))
        };
        let rounded_x = round_to_fit(across, origin.snapped.width, repeat.x);
        let rounded_y = round_to_fit(down, origin.snapped.height, repeat.y);
        // A side that is `auto` keeps its ratio to the other one after that
        // was rounded.
        let (x, y) = size_values(size);
        let follows = |value: &LengthPercentageAuto, repeat: RepeatStyle| {
            *value == LengthPercentageAuto::Auto && repeat != RepeatStyle::Round
        };
        let rounded = if follows(y, repeat.y) {
            [rounded_x, layout_unit(down * rounded_x / across)]
        } else if follows(x, repeat.x) {
            [layout_unit(across * rounded_y / down), rounded_y]
        } else {
            [rounded_x, rounded_y]
        };
        TileSize {
            rounded,
            exact: [across, down],
        }
    }
}

/// The width and height of a `background-size`. Those of `cover` and `contain`
/// are `auto`.
fn size_values(size: &BackgroundSize) -> (&LengthPercentageAuto, &LengthPercentageAuto) {
    match size {
        BackgroundSize::Size(x, y) => (x, y),
        BackgroundSize::Cover | BackgroundSize::Contain => {
            (&LengthPercentageAuto::Auto, &LengthPercentageAuto::Auto)
        }
    }
}

/// The size that an image of the size `natural` is drawn at in `origin`, in
/// pixels.
///
/// A side that is `auto` keeps the ratio of the image. If both are, the image
/// has its own size. Without such a size, `auto` is the side of the area.
///
/// Two things are as in Chromium: percentages of an image with a size of its
/// own refer to the area before it is snapped, and the side that follows from
/// the other one in `contain` is whole pixels.
fn image_size(
    size: &BackgroundSize,
    origin: &Area,
    natural: Option<[f32; 2]>,
    scale: f32,
) -> [f32; 2] {
    let area = [origin.snapped.width, origin.snapped.height];
    let basis = match natural {
        Some(_) => origin.exact,
        None => origin.snapped,
    };
    let side = |value: &LengthPercentageAuto, area: f32| match value {
        LengthPercentageAuto::Auto => None,
        LengthPercentageAuto::LengthPercentage(value) => {
            Some(layout_unit(pixels(value, area, scale)).max(0.0))
        }
    };
    let (x, y) = size_values(size);
    let (across, down) = (side(x, basis.width), side(y, basis.height));
    let Some(natural) = natural else {
        return [across.unwrap_or(area[0]), down.unwrap_or(area[1])];
    };
    match (across, down) {
        (Some(across), Some(down)) => [across, down],
        (Some(across), None) => [across, layout_unit(across * natural[1] / natural[0])],
        (None, Some(down)) => [layout_unit(down * natural[0] / natural[1]), down],
        (None, None) => {
            let fitted = FittedSizes::of(area, natural);
            match size {
                BackgroundSize::Size(..) => natural,
                BackgroundSize::Cover => fitted.cover,
                BackgroundSize::Contain => {
                    let [width, height] = fitted.contain;
                    if fitted.covers_width {
                        [round(width).max(1.0), height]
                    } else {
                        [width, round(height).max(1.0)]
                    }
                }
            }
        }
    }
}

/// One axis of the areas that decide where the tiles of a layer go.
struct AxisAreas {
    /// What the layer paints.
    painted: Extent,
    painted_snapped: Extent,
    /// What the position of its image refers to.
    origin: Extent,
    origin_snapped: Extent,
    /// How far [`Area::start`] of the origin is from that of the painted area.
    offset: f32,
    /// The same for the first tile of `background-repeat: space`.
    space_offset: f32,
    scale: f32,
}

/// The tiles of a layer along one axis.
struct AxisTiles {
    tile: Extent,
    spacing: f32,
    repeats: bool,
    /// What the tiles show of the painted area, in whole pixels.
    shown: Extent,
    /// The length that the image is drawn at.
    size: f32,
    /// The part of `shown` that is inside the snapped painted area.
    within: Extent,
    /// The length of `within` before it was snapped.
    exact: f32,
}

impl AxisAreas {
    /// Where the tiles go. `None` if none of them shows.
    ///
    /// `tile` is the length of a tile and `unrounded` its length before
    /// `background-repeat: round`.
    fn tiles(
        &self,
        tile: f32,
        unrounded: f32,
        position: &LengthPercentage,
        repeat: RepeatStyle,
    ) -> Option<AxisTiles> {
        if tile <= 0.0 {
            return None;
        }
        // From the start of the painted area to that of the first tile.
        let origin = self.origin.start - self.painted.start;
        match repeat {
            RepeatStyle::Space => match self.space_between(tile) {
                Some(spacing) => Some(self.repeated(tile, spacing, self.space_offset)),
                None => {
                    let offset = origin + self.position(position, self.origin, unrounded);
                    self.single(tile, unrounded, position, offset)
                }
            },
            RepeatStyle::Round => {
                let offset = origin + self.position(position, self.origin_snapped, unrounded);
                Some(self.repeated(tile, 0.0, offset))
            }
            RepeatStyle::Repeat => {
                let offset = origin + self.position(position, self.origin, unrounded);
                Some(self.repeated(tile, 0.0, offset))
            }
            RepeatStyle::NoRepeat => {
                let offset = origin + self.position(position, self.origin, unrounded);
                self.single(tile, unrounded, position, offset)
            }
        }
    }

    /// The gap between tiles of `background-repeat: space`. `None` if no two
    /// tiles fit, so that there is one, which does not repeat.
    fn space_between(&self, tile: f32) -> Option<f32> {
        let area = self.origin_snapped.length;
        let count = (area / tile).floor();
        (count > 1.0).then(|| layout_unit((area - count * tile) / (count - 1.0)).max(0.0))
    }

    /// The `background-position` `position` of an image of the length `tile`
    /// in `area`, in pixels.
    fn position(&self, position: &LengthPercentage, area: Extent, tile: f32) -> f32 {
        layout_unit(pixels(position, area.length - tile, self.scale))
    }

    /// Tiles that repeat over the whole painted area. One of them starts at
    /// `offset`.
    fn repeated(&self, tile: f32, spacing: f32, offset: f32) -> AxisTiles {
        let phase = offset.rem_euclid(tile + spacing);
        let mut start = self.painted_snapped.start + phase;
        if phase > 0.0 {
            start -= tile + spacing;
        }
        AxisTiles {
            tile: Extent {
                start,
                length: tile,
            },
            spacing,
            // A tile that covers the area is the only one.
            repeats: start + tile < self.painted_snapped.end(),
            shown: self.painted_snapped,
            size: tile,
            within: self.painted_snapped,
            exact: self.painted.length,
        }
    }

    /// The only tile, which starts at `offset`. `None` if it ends before the
    /// painted area starts.
    fn single(
        &self,
        tile: f32,
        unrounded: f32,
        position: &LengthPercentage,
        offset: f32,
    ) -> Option<AxisTiles> {
        // It starts on a whole pixel, or before the painted area. What it
        // shows is rounded to whole pixels.
        let (start, shown_start) = if offset > 0.0 {
            let start = round(self.painted.start + offset);
            (start, start)
        } else {
            let start = self.painted_snapped.start;
            (start + offset, start)
        };
        if start + tile <= shown_start {
            return None;
        }
        let visible = if offset > 0.0 {
            tile
        } else {
            tile + self.offset + self.position(position, self.origin_snapped, unrounded)
        };
        let shown_end = shown_start + round(visible).max(1.0);
        let shown = Extent {
            start: shown_start,
            length: shown_end - shown_start,
        };
        Some(AxisTiles {
            tile: Extent {
                start,
                length: tile.min(shown_end - start),
            },
            spacing: 0.0,
            repeats: false,
            shown,
            size: tile,
            within: shown.intersection(self.painted_snapped),
            exact: (tile + offset.min(0.0)).min(self.painted.length - offset.max(0.0)),
        })
    }
}

impl AxisTiles {
    /// The same tiles for an image file that is `natural` pixels long.
    ///
    /// As in Chromium, this changes a tile that is the only one: what it shows
    /// before snapping fills all the whole pixels it shows on. It also starts
    /// and ends between two pixels of the image if it nearly does.
    fn of_file(mut self, natural: f32) -> AxisTiles {
        let ahead = self.within.start - self.tile.start;
        let is_only_one = ahead + self.exact <= self.size + 1.0 / 64.0;
        if !is_only_one || self.exact <= 0.0 || self.within.length <= 0.0 {
            return self;
        }
        self.repeats = false;
        let per_pixel = natural / self.size;
        let settle = |place: f32| {
            let whole = round(place);
            if (place - whole).abs() < NEARLY_WHOLE {
                whole
            } else {
                place
            }
        };
        let from = settle(ahead * per_pixel);
        let to = settle((ahead + self.exact) * per_pixel);
        if to > from {
            let size = self.within.length * natural / (to - from);
            self.tile = Extent {
                start: self.within.start - from * size / natural,
                length: size,
            };
            self.size = size;
        }
        self
    }
}
