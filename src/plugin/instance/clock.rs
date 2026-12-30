//! [`UiClock`], and the time of each document.

use super::{UiDocument, UiInstance};
use crate::Clock;
use bevy::time::{Real, Time, Virtual};
use bevy_ecs::prelude::*;
use std::time::Duration;

/// How fast the animations and transitions of a [`UiDocument`] run.
///
/// Put it on the entity of the document to slow them down, speed them up or stop
/// them, such as for a HUD behind a pause screen. Without it they follow the
/// virtual time of the frame.
///
/// Smooth scrolling always runs on real time, also while this is paused.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct UiClock {
    /// How many seconds of the document's time pass per virtual second. The
    /// default is 1. A value that is not a finite number above zero counts as 0.
    pub speed: f32,
    /// Whether the document's time stands still.
    pub paused: bool,
}

impl Default for UiClock {
    fn default() -> Self {
        Self {
            speed: 1.0,
            paused: false,
        }
    }
}

impl UiClock {
    /// Whether the document's time advances while the virtual time does.
    pub(super) fn runs(&self) -> bool {
        !self.paused && advances(self.speed)
    }
}

/// Whether time advances at this speed.
fn advances(speed: f32) -> bool {
    speed.is_finite() && speed > 0.0
}

/// Advances the time of every instance and gives it to the document.
///
/// A hidden document that animates gets its real time only, so that its smooth
/// scrolling goes on. It gets its scene time only if it is styled anyway:
/// transitions that a change starts then start on time, while animations wait.
pub(in crate::plugin) fn tick(
    time: Res<Time<Virtual>>,
    real: Res<Time<Real>>,
    mut instances: Query<(&UiDocument, Option<&UiClock>, &mut UiInstance)>,
) {
    let delta = time.delta();
    for (document, clock, mut instance) in &mut instances {
        let instance = instance.bypass_change_detection();
        let speed = clock.map_or(1.0, |clock| if clock.paused { 0.0 } else { clock.speed });
        let now = instance.clock.map_or(Clock::default(), |last| Clock {
            scene: advance(last.scene, delta, speed),
            real: last.real.saturating_add(real.delta()),
        });
        instance.clock = Some(now);
        let sheets_set = std::mem::take(&mut instance.sheets_set);
        let dom = instance.document.dom();
        if document.visible
            || sheets_set
            || dom.is_dirty()
            || dom.unlisted()
            || !instance.document.is_animating()
        {
            instance.document.set_clock(now);
        } else {
            // A scene time before the current one leaves the document's as it is.
            instance.document.set_clock(Clock {
                scene: Duration::ZERO,
                real: now.real,
            });
        }
    }
}

/// `scene` advanced by `delta` times `speed`, at most to [`Duration::MAX`].
pub(super) fn advance(scene: Duration, delta: Duration, speed: f32) -> Duration {
    let speed = if advances(speed) {
        f64::from(speed)
    } else {
        0.0
    };
    Duration::try_from_secs_f64(delta.as_secs_f64() * speed)
        .map_or(Duration::MAX, |step| scene.saturating_add(step))
}
