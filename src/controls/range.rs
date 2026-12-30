//! The bounds, the steps and the position of a range, and the value of a
//! progress.

use super::{
    ControlKind,
    number::{format_number, parse_number},
};
use crate::{Dom, NodeId};

/// The bounds and the step of a range.
#[derive(Clone, Copy, Debug)]
pub(super) struct Range {
    min: f64,
    max: f64,
    /// The distance between two allowed values. `None` for `step="any"`,
    /// which allows every value.
    step: Option<f64>,
    /// The value that the steps are counted from.
    base: f64,
}

/// A change of a range's value by the user.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum RangeStep {
    /// Down by the `step`, or by a hundredth of the range where it is `any`.
    Down,
    /// Up by as much.
    Up,
    /// Down by a tenth of the range, but at least by a step.
    PageDown,
    /// Up by as much.
    PageUp,
    /// To the minimum.
    Min,
    /// To the maximum.
    Max,
    /// To this share of the range, from 0 to 1. The pointer puts the thumb
    /// there.
    At(f64),
}

impl Range {
    /// The bounds and the step of the range `node`, from its attributes as
    /// Chromium reads them:
    ///
    /// - `min` is 0 by default.
    /// - `max` is 100 by default, and at least `min`.
    /// - `step` is 1 by default, and where it is not above 0.
    /// - The steps count from `min`, else from `value`, else from 0.
    pub(super) fn of(dom: &Dom, node: NodeId) -> Range {
        let number = |name: &str| dom.attribute(node, name).and_then(parse_number);
        let min = number("min").unwrap_or(0.0);
        let max = number("max").unwrap_or(100.0).max(min);
        let step = match dom.attribute(node, "step") {
            Some(step) if step.eq_ignore_ascii_case("any") => None,
            step => Some(
                step.and_then(parse_number)
                    .filter(|&step| step > 0.0)
                    .unwrap_or(1.0),
            ),
        };
        let base = number("min").or_else(|| number("value")).unwrap_or(0.0);
        Range {
            min,
            max,
            step,
            base,
        }
    }

    /// The value that a range shows for the value `text`: the number,
    /// clamped and snapped, or the default where `text` is no number.
    pub(super) fn sanitize(self, text: Option<&str>) -> f64 {
        let number = text.and_then(parse_number);
        self.clamp(number.unwrap_or(self.default_value()))
    }

    /// The value of a range that has no valid one: halfway.
    fn default_value(self) -> f64 {
        let half = (self.max - self.min) / 2.0;
        // The difference of bounds near the largest number overflows.
        if half.is_finite() {
            self.min + half
        } else {
            self.min / 2.0 + self.max / 2.0
        }
    }

    /// `value` clamped to the bounds and rounded to a step, as Chromium's
    /// `StepRange::ClampValue` does it: halves are rounded away from zero,
    /// and a result outside of the bounds goes one step back in.
    fn clamp(self, value: f64) -> f64 {
        let value = value.min(self.max).max(self.min);
        let Some(step) = self.step else {
            return value;
        };
        // Chromium counts in decimals. Without `tidy`, the noise of binary
        // fractions could decide which way a half is rounded.
        let rounded = tidy(self.base + tidy((value - self.base) / step).round() * step);
        let rounded = if rounded > self.max {
            rounded - step
        } else if rounded < self.min {
            rounded + step
        } else {
            rounded
        };
        if rounded.is_finite() { rounded } else { value }
    }

    /// `value` after the user's `step`, clamped and snapped, as recorded from
    /// Chromium's keys and pointer.
    fn stepped(self, value: f64, step: RangeStep) -> f64 {
        let span = self.max - self.min;
        let small = self.step.unwrap_or(span / 100.0);
        let page = (span / 10.0).max(small);
        let new = match step {
            RangeStep::Down => value - small,
            RangeStep::Up => value + small,
            RangeStep::PageDown => value - page,
            RangeStep::PageUp => value + page,
            RangeStep::Min => self.min,
            RangeStep::Max => self.max,
            RangeStep::At(fraction) => self.at(fraction),
        };
        if !new.is_finite() {
            return value;
        }
        // Chromium counts in 15 decimal digits.
        self.clamp(tidy(new))
    }

    /// The number at `fraction` of the range, from 0 to 1.
    fn at(self, fraction: f64) -> f64 {
        let fraction = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let at = self.min + fraction * (self.max - self.min);
        // The difference of bounds near the largest number overflows.
        if at.is_finite() {
            at
        } else {
            self.min * (1.0 - fraction) + self.max * fraction
        }
    }

    /// Where `value` sits between the bounds, from 0 to 1.
    fn position(self, value: f64) -> f32 {
        // Halving first keeps the differences from overflowing.
        let span = self.max / 2.0 - self.min / 2.0;
        if span > 0.0 {
            (((self.clamp(value) / 2.0 - self.min / 2.0) / span) as f32).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// `number` rounded to 15 significant decimal digits, which an `f64` holds
/// exactly.
fn tidy(number: f64) -> f64 {
    format!("{number:.14e}").parse().unwrap_or(number)
}

impl Dom {
    /// Where the value of the range `node` sits between its bounds, from 0
    /// to 1. `None` for anything but a range.
    pub(crate) fn range_position(&self, node: NodeId) -> Option<f32> {
        if self.control_kind(node) != Some(ControlKind::Range) {
            return None;
        }
        let range = Range::of(self, node);
        let value = self.value(node).as_deref().and_then(parse_number);
        Some(range.position(value.unwrap_or(range.default_value())))
    }

    /// The value that the user's `step` gives the range `node`, as Chromium
    /// computes it. `None` for anything but a range.
    pub(crate) fn range_step(&self, node: NodeId, step: RangeStep) -> Option<String> {
        if self.control_kind(node) != Some(ControlKind::Range) {
            return None;
        }
        let range = Range::of(self, node);
        let value = self.value(node).as_deref().and_then(parse_number)?;
        Some(format_number(range.stepped(value, step)))
    }
}

/// How far a `<progress>` is.
pub(crate) struct Progress {
    /// Between 0 and `max`. It is 0 without a valid `value` attribute.
    pub(crate) value: f64,
    /// It is 1 unless the `max` attribute is above 0.
    pub(crate) max: f64,
}

/// How far the `<progress>` element `node` is.
pub(crate) fn progress(dom: &Dom, node: NodeId) -> Progress {
    let max = dom
        .attribute(node, "max")
        .and_then(parse_number)
        .filter(|&max| max > 0.0)
        .unwrap_or(1.0);
    let value = dom
        .attribute(node, "value")
        .and_then(parse_number)
        .unwrap_or(0.0)
        .clamp(0.0, max);
    Progress { value, max }
}
