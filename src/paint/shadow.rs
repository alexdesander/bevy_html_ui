//! Box shadows: the rounded rectangles that cast them, as Chromium makes them.

use super::{
    Radii, RoundedRect, Transform, bytes,
    geometry::{ALL_SIDES, Sides, inset, pixels, round, snap},
};
use crate::{Rect, css::values::Shadow, style::ComputedStyle};

/// What a shadow is made of, in pixels.
pub(super) struct Cast {
    /// What casts an outer shadow, or the hole in what casts an inset one.
    pub(super) shape: RoundedRect,
    /// Twice the standard deviation of the blur.
    pub(super) blur: f32,
    pub(super) color: [u8; 4],
}

/// A box that has shadows.
pub(super) struct ShadowBox {
    /// The border box for outer shadows, and the padding box for inset ones.
    pub(super) shape: RoundedRect,
    /// Which sides are sides of the box. The others are where a line cuts it,
    /// and shadows go on beyond them.
    pub(super) edges: Sides<bool>,
    pub(super) scale: f32,
    /// The map to the document, if shadows are snapped to its pixels instead
    /// of those of the box's space. See [`Transform::snaps_shadows`].
    pub(super) to_document: Option<Transform>,
}

/// The lengths of a shadow in pixels.
struct Lengths {
    x: f32,
    y: f32,
    blur: f32,
    spread: f32,
}

impl Lengths {
    fn of(shadow: &Shadow, scale: f32) -> Lengths {
        let length = |value| pixels(value, 0.0, scale);
        Lengths {
            x: length(&shadow.x),
            y: length(&shadow.y),
            blur: length(&shadow.blur),
            spread: length(&shadow.spread),
        }
    }

    /// How far the shadow can be from its box at most, in whole pixels.
    fn reach(&self) -> f32 {
        let moved = self.x.abs().max(self.y.abs());
        (self.blur.abs() * 1.5 + self.spread.abs() + moved).ceil()
    }
}

impl ShadowBox {
    /// The outer shadows of `style`, or its inset ones, in the order that they
    /// paint in: the last one first. Those that do not show are left out.
    pub(super) fn casts(&self, style: &ComputedStyle, inset: bool) -> impl Iterator<Item = Cast> {
        style
            .rare
            .box_shadow
            .iter()
            .rev()
            .filter(move |shadow| shadow.inset == inset)
            .filter_map(move |shadow| {
                let color = bytes(style.color_of(shadow.color));
                let Rect { width, height, .. } = self.shape.rect;
                if color[3] == 0 || width <= 0.0 || height <= 0.0 {
                    return None;
                }
                let lengths = Lengths::of(shadow, self.scale);
                Some(Cast {
                    shape: if inset {
                        self.hole(&lengths)
                    } else {
                        self.outer_shape(&lengths)?
                    },
                    blur: lengths.blur.max(0.0),
                    color,
                })
            })
    }

    /// `shape`, which is cut out of outer shadows or clips inset ones. If it is
    /// square, it is put on whole pixels of the document.
    pub(super) fn cutout(&self, shape: RoundedRect) -> RoundedRect {
        match self.to_document {
            Some(map) if shape.radii.is_zero() => RoundedRect {
                rect: change_in_document(map, shape.rect, |rect| snap(rect, 1.0)),
                ..shape
            },
            _ => shape,
        }
    }

    /// The shape that casts an outer shadow. `None` if nothing of it is left,
    /// or if it lies exactly under the box.
    fn outer_shape(&self, lengths: &Lengths) -> Option<RoundedRect> {
        let &Lengths { x, y, spread, .. } = lengths;
        let blur = lengths.blur.max(0.0);
        if x == 0.0 && y == 0.0 && blur <= 0.0 && spread == 0.0 {
            return None;
        }
        let mut cast = grown(self.shape, spread);
        self.extend_cut_sides(&mut cast.rect, lengths.reach());
        cast.rect.x += x;
        cast.rect.y += y;
        if blur > 0.0 {
            let scales = self.to_document.map_or([1.0; 2], Transform::scales);
            let blur = blur * (scales[0] * scales[1]).sqrt();
            let room = room_between_corners(cast, scales);
            cast.rect = match self.to_document {
                Some(map) => {
                    change_in_document(map, cast.rect, |rect| blurred_rect(rect, room, blur))
                }
                None => blurred_rect(cast.rect, room, blur),
            };
        }
        (cast.rect.width > 0.0 && cast.rect.height > 0.0).then_some(cast)
    }

    /// The hole in an inset shadow.
    fn hole(&self, lengths: &Lengths) -> RoundedRect {
        let mut hole = grown(self.shape, -lengths.spread);
        self.extend_cut_sides(&mut hole.rect, lengths.reach());
        hole.rect.x += lengths.x;
        hole.rect.y += lengths.y;
        hole
    }

    /// Moves the sides of `rect` where a line cuts the box outward by `by`.
    fn extend_cut_sides(&self, rect: &mut Rect, by: f32) {
        let [top, right, bottom, left] = self.edges.map(|own| if own { 0.0 } else { by });
        rect.x -= left;
        rect.y -= top;
        rect.width += left + right;
        rect.height += top + bottom;
    }
}

/// Where the outer shadows of `style` can show around `rect`, the part of a box
/// on one line, whose own sides `edges` says. `None` if the box is whole, so
/// that nothing limits them.
///
/// They do not show beyond a side where a line cuts the box. As in Chromium,
/// they are also cut off at whole pixels elsewhere.
pub(super) fn visible_area(
    style: &ComputedStyle,
    rect: Rect,
    edges: Sides<bool>,
    scale: f32,
) -> Option<Rect> {
    if edges == ALL_SIDES {
        return None;
    }
    let reach: Sides<f32> = style
        .rare
        .box_shadow
        .iter()
        .filter(|shadow| !shadow.inset)
        .map(|shadow| {
            let Lengths { x, y, blur, spread } = Lengths::of(shadow, scale);
            let around = (blur * 1.5).ceil() + spread;
            [around - y, around + x, around + y, around - x]
        })
        .reduce(|a, b| std::array::from_fn(|side| a[side].max(b[side])))?;
    let outward = std::array::from_fn(|side| {
        if edges[side] {
            -reach[side].max(0.0)
        } else {
            0.0
        }
    });
    Some(snap(inset(rect, outward), 1.0))
}

/// The padding box of the border box `shape` with borders of `widths`.
pub(super) fn padding_box(shape: RoundedRect, widths: Sides<f32>) -> RoundedRect {
    RoundedRect {
        rect: inset(shape.rect, widths),
        radii: shape.radii.inset(widths),
    }
}

/// `shape` with each side moved outward by `by` pixels, or inward if that is
/// negative, and with corners to match.
pub(super) fn grown(shape: RoundedRect, by: f32) -> RoundedRect {
    let Rect {
        x,
        y,
        width,
        height,
    } = shape.rect;
    let rect = Rect {
        x: x - by,
        y: y - by,
        width: (width + 2.0 * by).max(0.0),
        height: (height + 2.0 * by).max(0.0),
    };
    if by <= 0.0 {
        let radii = shape.radii.inset([-by; 4]).fitted(rect);
        return RoundedRect { rect, radii };
    }
    let corner = |[rx, ry]: [f32; 2]| {
        if rx <= 0.0 || ry <= 0.0 {
            return [0.0; 2];
        }
        // CSS Backgrounds 3 section 6.1.1: a radius smaller than the growth
        // grows less, so that a nearly square corner stays so.
        let coverage = 2.0 * (rx / width).min(ry / height);
        [rx, ry].map(|radius| {
            if radius > by || coverage > 1.0 {
                return radius + by;
            }
            let rest = 1.0 - radius / by;
            radius + by * (1.0 - rest.powi(3) * (1.0 - coverage.powi(3)))
        })
    };
    let Radii {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    } = shape.radii;
    RoundedRect {
        rect,
        radii: Radii {
            top_left: corner(top_left),
            top_right: corner(top_right),
            bottom_right: corner(bottom_right),
            bottom_left: corner(bottom_left),
        }
        .fitted(rect),
    }
}

/// Maps `rect` by `map`, applies `change` there and maps the result back.
fn change_in_document(map: Transform, rect: Rect, change: impl Fn(Rect) -> Rect) -> Rect {
    let bounds = map.bounds(rect);
    let changed = change(bounds);
    match map.inverse() {
        Some(inverse) if changed != bounds => inverse.bounds(changed),
        // Without a change, mapping back would only add rounding errors.
        _ => rect,
    }
}

/// How much room is left between the round corners of `shape`, along the axis
/// with less of it, in pixels of the document. `scales` is how long a pixel of
/// `shape` is there along each axis. `None` if no corner is round.
fn room_between_corners(shape: RoundedRect, scales: [f32; 2]) -> Option<f32> {
    let RoundedRect { rect, radii } = shape;
    if radii.is_zero() {
        return None;
    }
    let Radii {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    } = radii;
    let across = top_left[0].max(bottom_left[0]) + top_right[0].max(bottom_right[0]);
    let down = top_left[1].max(top_right[1]) + bottom_left[1].max(bottom_right[1]);
    let room_x = (rect.width - across) * scales[0];
    let room_y = (rect.height - down) * scales[1];
    Some(room_x.min(room_y))
}

/// The rectangle in which Chromium blurs the shape `rect` of an outer shadow.
/// `room` is that of [`room_between_corners`].
///
/// - A square shape is on the nearest whole pixels. Where that would leave out
///   a pixel that the shape touches, the shape is instead off by how the width
///   of the blur is rounded.
/// - A round shape is on the whole pixels around it, unless its corners are so
///   close that their blurs meet.
fn blurred_rect(rect: Rect, room: Option<f32>, blur: f32) -> Rect {
    let Some(room) = room else {
        let along = |start: f32, length: f32| {
            let end = start + length;
            let (mut snapped_start, mut snapped_end) = (round(start), round(end));
            if snapped_end - snapped_start < end.ceil() - start.floor() {
                let width = (3.0 * blur).ceil();
                let margin = (width * 0.5).floor();
                snapped_start += 1.5 * blur - margin;
                snapped_end += 1.5 * blur - (width - margin);
            }
            (snapped_start, snapped_end - snapped_start)
        };
        let (x, width) = along(rect.x, rect.width);
        let (y, height) = along(rect.y, rect.height);
        return Rect {
            x,
            y,
            width,
            height,
        };
    };
    if room <= 2.8 * blur {
        return rect;
    }
    let (left, top) = (rect.x.floor(), rect.y.floor());
    Rect {
        x: left,
        y: top,
        width: (rect.x + rect.width).ceil() - left,
        height: (rect.y + rect.height).ceil() - top,
    }
}
