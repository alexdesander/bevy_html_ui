//! The value between two values of one type.
//!
//! The functions return none where the two values do not match.

use std::sync::Arc;

use crate::css::values::{
    BackgroundSize, CalcNode, Color, CornerRadius, Layers, Length, LengthPercentage,
    LengthPercentageAuto, Position2, Shadow,
};

pub(super) fn lerp(a: f64, b: f64, progress: f64) -> f64 {
    a + (b - a) * progress
}

/// `value` as a finite `f32`, 0 if it is not a number.
pub(super) fn finite(value: f64) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        (value as f32).clamp(f32::MIN, f32::MAX)
    }
}

pub(super) fn number(a: f32, b: f32, progress: f64) -> f32 {
    finite(lerp(f64::from(a), f64::from(b), progress))
}

/// An integer between `a` and `b`, rounded to the nearest one, halves up.
pub(super) fn integer(a: i32, b: i32, progress: f64) -> i32 {
    let value = (lerp(f64::from(a), f64::from(b), progress) + 0.5).floor();
    value.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

pub(super) const fn px(value: f32) -> LengthPercentage {
    LengthPercentage::Length(Length::Px(value))
}

/// The px of a computed length, or none if it holds a percentage.
pub(super) fn px_of(value: &LengthPercentage) -> Option<f32> {
    match value {
        LengthPercentage::Length(Length::Px(px)) => Some(*px),
        _ => None,
    }
}

/// The two parts of a computed length or percentage.
struct LengthParts {
    /// The percentage, as a fraction.
    fraction: f64,
    px: f64,
}

/// The parts of `value`, or none if it is not computed and holds a relative
/// length.
fn parts(value: &LengthPercentage) -> Option<LengthParts> {
    let (fraction, px) = match value {
        LengthPercentage::Length(Length::Px(px)) => (0.0, *px),
        LengthPercentage::Percentage(fraction) => (*fraction, 0.0),
        LengthPercentage::Calc(calc) => {
            let computed = CalcNode {
                percentage: calc.percentage,
                px: calc.px,
                ..CalcNode::default()
            };
            if **calc != computed {
                return None;
            }
            (calc.percentage, calc.px)
        }
        LengthPercentage::Length(_) => return None,
    };
    Some(LengthParts {
        fraction: f64::from(fraction),
        px: f64::from(px),
    })
}

/// A length or percentage between `a` and `b`. A length and a percentage mix
/// in a `calc()`.
pub(super) fn length(
    a: &LengthPercentage,
    b: &LengthPercentage,
    progress: f64,
    non_negative: bool,
) -> Option<LengthPercentage> {
    let (from, to) = (parts(a)?, parts(b)?);
    let floor = |value: f32| if non_negative { value.max(0.0) } else { value };
    let fraction = finite(lerp(from.fraction, to.fraction, progress));
    let px = finite(lerp(from.px, to.px, progress));
    let is_px = |value: &LengthPercentage| matches!(value, LengthPercentage::Length(_));
    let is_fraction = |value: &LengthPercentage| matches!(value, LengthPercentage::Percentage(_));
    Some(if is_px(a) && is_px(b) {
        self::px(floor(px))
    } else if (is_fraction(a) && is_fraction(b)) || px == 0.0 {
        LengthPercentage::Percentage(floor(fraction))
    } else {
        LengthPercentage::Calc(Arc::new(CalcNode {
            percentage: fraction,
            px,
            ..CalcNode::default()
        }))
    })
}

/// A color between `a` and `b`, interpolated in premultiplied sRGB.
pub(super) fn color(a: Color, b: Color, progress: f64) -> Option<Color> {
    let channels = |color: Color| match color {
        Color::Rgba { r, g, b, a } => Some([r, g, b, a].map(f64::from)),
        Color::CurrentColor => None,
    };
    let (from, to) = (channels(a)?, channels(b)?);
    let alpha = lerp(from[3], to[3], progress).clamp(0.0, 255.0);
    if alpha == 0.0 {
        return Some(Color::TRANSPARENT);
    }
    let channel = |index: usize| {
        let premultiplied = lerp(
            from[index] * from[3] / 255.0,
            to[index] * to[3] / 255.0,
            progress,
        );
        (premultiplied * 255.0 / alpha).round().clamp(0.0, 255.0) as u8
    };
    Some(Color::Rgba {
        r: channel(0),
        g: channel(1),
        b: channel(2),
        a: alpha.round() as u8,
    })
}

pub(super) fn corner(a: &CornerRadius, b: &CornerRadius, progress: f64) -> Option<CornerRadius> {
    Some(CornerRadius {
        horizontal: length(&a.horizontal, &b.horizontal, progress, true)?,
        vertical: length(&a.vertical, &b.vertical, progress, true)?,
    })
}

pub(super) fn position(a: &Position2, b: &Position2, progress: f64) -> Option<Position2> {
    Some(Position2 {
        x: length(&a.x, &b.x, progress, false)?,
        y: length(&a.y, &b.y, progress, false)?,
    })
}

/// Interpolates two lists of layers of the same length layer by layer, with
/// `each`.
pub(super) fn layers<T: Clone>(
    a: &Layers<T>,
    b: &Layers<T>,
    mut each: impl FnMut(&T, &T) -> Option<T>,
) -> Option<Layers<T>> {
    if a.len() != b.len() {
        return None;
    }
    let mut out = Vec::with_capacity(a.len());
    for (a, b) in a.iter().zip(b.iter()) {
        out.push(each(a, b)?);
    }
    // A list is only made from another one, so the values go into the shape
    // of `a`.
    let mut index = 0;
    Some(a.map(|_| {
        index += 1;
        out[index - 1].clone()
    }))
}

pub(super) fn background_size(
    a: &BackgroundSize,
    b: &BackgroundSize,
    progress: f64,
) -> Option<BackgroundSize> {
    let side = |a: &LengthPercentageAuto, b: &LengthPercentageAuto| match (a, b) {
        (LengthPercentageAuto::Auto, LengthPercentageAuto::Auto) => {
            Some(LengthPercentageAuto::Auto)
        }
        (LengthPercentageAuto::LengthPercentage(a), LengthPercentageAuto::LengthPercentage(b)) => {
            length(a, b, progress, true).map(LengthPercentageAuto::LengthPercentage)
        }
        _ => None,
    };
    match (a, b) {
        (BackgroundSize::Size(aw, ah), BackgroundSize::Size(bw, bh)) => {
            Some(BackgroundSize::Size(side(aw, bw)?, side(ah, bh)?))
        }
        _ => None,
    }
}

/// Interpolates two lists of shadows one by one. Transparent shadows fill up
/// the shorter list. An `inset` shadow does not match one that is not.
pub(super) fn shadows(a: &[Shadow], b: &[Shadow], progress: f64) -> Option<Arc<[Shadow]>> {
    let transparent = |like: &Shadow| Shadow {
        x: px(0.0),
        y: px(0.0),
        blur: px(0.0),
        spread: px(0.0),
        color: Color::TRANSPARENT,
        inset: like.inset,
    };
    let count = a.len().max(b.len());
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let (from, to) = match (a.get(index), b.get(index)) {
            (Some(from), Some(to)) => (from.clone(), to.clone()),
            (Some(from), None) => (from.clone(), transparent(from)),
            (None, Some(to)) => (transparent(to), to.clone()),
            (None, None) => return None,
        };
        if from.inset != to.inset {
            return None;
        }
        out.push(Shadow {
            x: length(&from.x, &to.x, progress, false)?,
            y: length(&from.y, &to.y, progress, false)?,
            blur: length(&from.blur, &to.blur, progress, true)?,
            spread: length(&from.spread, &to.spread, progress, false)?,
            color: color(from.color, to.color, progress)?,
            inset: from.inset,
        });
    }
    Some(out.into())
}
