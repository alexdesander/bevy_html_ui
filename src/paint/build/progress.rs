//! The moving part of an indeterminate progress bar in the default look.

use std::time::Duration;

use crate::{
    ControlKind,
    css::values::Visibility,
    layout::{BoxId, BoxTree},
    style::Styles,
};

/// How much of the bar the moving part covers. Recorded from Chromium.
pub(super) const SWEEP_SHARE: f32 = 0.2;

/// How many seconds the moving part takes from one end to the other and back.
/// Recorded from Chromium.
const SWEEP_PERIOD: f64 = 2.5;

/// Where the moving part starts at the clock time `time`, as a share of the
/// bar. It moves at an even speed.
pub(super) fn sweep_start(time: Duration) -> f32 {
    let phase = (time.as_secs_f64() / SWEEP_PERIOD).fract() as f32;
    (1.0 - SWEEP_SHARE) * (1.0 - (2.0 * phase - 1.0).abs())
}

/// Whether the box `id` is an indeterminate progress bar in the default look,
/// so that it has a part that moves with the clock.
pub(crate) fn sweeps(boxes: &BoxTree, styles: &Styles, id: BoxId) -> bool {
    let node = boxes.boxes.get(id.index()).and_then(|layout| layout.node);
    let Some(node) = node.filter(|node| node.pseudo().is_none()) else {
        return false;
    };
    styles.get(node.node(), None).is_some_and(|style| {
        style.visibility == Visibility::Visible
            && style.rare.control.as_ref().is_some_and(|look| {
                look.kind == ControlKind::Progress && look.position.is_none() && look.default_look
            })
    })
}
