//! Lengths and rectangles in pixels, rounded as Chromium rounds them.

use crate::{
    Rect,
    css::values::{Length, LengthPercentage},
    layout::layout_unit,
    limits::MAX_LENGTH,
};

/// One value for each side of a box: top, right, bottom, left.
pub(super) type Sides<T> = [T; 4];

/// One value for each corner of a box: top left, top right, bottom right,
/// bottom left.
pub(super) type Corners<T> = [T; 4];

/// The sides of a box that is whole, not cut by the end of a line.
pub(super) const ALL_SIDES: Sides<bool> = [true; 4];

/// `value` rounded to a whole number, halves up, as Chromium rounds layout
/// units to pixels.
pub(super) fn round(value: f32) -> f32 {
    (value + 0.5).floor()
}

/// The width in whole pixels of a line that is 1 CSS px wide.
pub(super) fn hairline(scale: f32) -> f32 {
    scale.round().max(1.0)
}

/// A computed length or percentage in pixels at `scale`. Percentages refer to
/// `basis`, which is in pixels. The result is finite and not longer than
/// lengths may be.
pub(super) fn pixels(value: &LengthPercentage, basis: f32, scale: f32) -> f32 {
    let pixels = match value {
        LengthPercentage::Length(Length::Px(px)) => px * scale,
        LengthPercentage::Percentage(fraction) => fraction * basis,
        LengthPercentage::Calc(calc) => calc.px * scale + calc.percentage * basis,
        // Computed lengths are always in px.
        LengthPercentage::Length(_) => 0.0,
    };
    let most = MAX_LENGTH * scale.max(1.0);
    if pixels.is_finite() {
        pixels.clamp(-most, most)
    } else {
        0.0
    }
}

/// `rect`, in CSS px, in whole pixels at `scale`. Each edge is rounded on its
/// own.
///
/// Recorded from Chromium 158 with solid boxes and
/// `chromium --headless --screenshot`:
///
/// | Box | Scale | Pixels |
/// | --- | --- | --- |
/// | x = 10.4, width 20.3 | 1 | 10 to 30, which are 21, not the rounded width of 20 |
/// | x = 10.4, width 20.3 | 2 | 21 to 60, as the edges are at 20.8 and 61.4 |
/// | x = 40.6, width 20.3 | 1 | 41 to 60 |
/// | x = 40.6, width 20.3 | 2 | 81 to 121 |
/// | x = 70.5, width 10 | 1 | 71 to 80, as halves round up |
pub(super) fn snap(rect: Rect, scale: f32) -> Rect {
    let x = round(rect.x * scale);
    let y = round(rect.y * scale);
    let right = round((rect.x + rect.width) * scale);
    let bottom = round((rect.y + rect.height) * scale);
    Rect {
        x,
        y,
        width: (right - x).max(0.0),
        height: (bottom - y).max(0.0),
    }
}

/// `rect`, in CSS px, in pixels at `scale`, not rounded.
pub(super) fn scaled(rect: Rect, scale: f32) -> Rect {
    Rect {
        x: rect.x * scale,
        y: rect.y * scale,
        width: rect.width * scale,
        height: rect.height * scale,
    }
}

/// `rect` with each side moved inward by its inset. A negative inset moves
/// the side outward.
pub(super) fn inset(rect: Rect, [top, right, bottom, left]: Sides<f32>) -> Rect {
    Rect {
        x: rect.x + left,
        y: rect.y + top,
        width: (rect.width - left - right).max(0.0),
        height: (rect.height - top - bottom).max(0.0),
    }
}

/// The rectangle of `width` and `height` in the middle of `rect`, moved to
/// whole pixels.
pub(super) fn centered(rect: Rect, width: f32, height: f32) -> Rect {
    Rect {
        x: rect.x + ((rect.width - width) / 2.0).round(),
        y: rect.y + ((rect.height - height) / 2.0).round(),
        width,
        height,
    }
}

/// `rect` moved by `(x, y)`.
pub(super) fn moved(rect: Rect, (x, y): (f32, f32)) -> Rect {
    Rect {
        x: rect.x + x,
        y: rect.y + y,
        ..rect
    }
}

/// The overlap of `a` and `b`. Its size is 0 where they do not overlap.
pub(super) fn intersection(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    Rect {
        x,
        y,
        width: (right - x).max(0.0),
        height: (bottom - y).max(0.0),
    }
}

/// The smallest rectangle around all of `rects`, those without an area
/// included. `None` if there are none.
pub(super) fn bounds_of(rects: impl IntoIterator<Item = Rect>) -> Option<Rect> {
    // `reduce` is much faster than a loop here, as many callers chain iterators.
    let [left, top, right, bottom] = rects
        .into_iter()
        .map(|rect| [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height])
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })?;
    Some(Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

/// Whether all four numbers of `rect` are finite.
pub(super) fn is_finite(rect: Rect) -> bool {
    [rect.x, rect.y, rect.width, rect.height]
        .iter()
        .all(|number| number.is_finite())
}

/// How an image keeps its ratio in an area of another ratio.
pub(super) struct FittedSizes {
    /// The smallest size that covers the area.
    pub(super) cover: [f32; 2],
    /// The largest size that fits in the area.
    pub(super) contain: [f32; 2],
    /// Whether `cover` is as wide as the area and `contain` as high as it.
    /// Otherwise it is the other way around.
    pub(super) covers_width: bool,
}

impl FittedSizes {
    /// The sizes in an area of `width` and `height` for an image of the size
    /// `natural`, whose sides must be more than 0.
    pub(super) fn of([width, height]: [f32; 2], natural: [f32; 2]) -> FittedSizes {
        let [x, y] = natural;
        let covers_width = width * y > height * x;
        let of_width = [width, layout_unit(width * y / x)];
        let of_height = [layout_unit(height * x / y), height];
        let (cover, contain) = if covers_width {
            (of_width, of_height)
        } else {
            (of_height, of_width)
        };
        FittedSizes {
            cover,
            contain,
            covers_width,
        }
    }
}
