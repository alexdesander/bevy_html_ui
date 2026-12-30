//! The input method of the window: on while a text field takes it, and at the
//! caret.

use super::{Session, TextTarget};
use crate::{Rect, plugin::input::State};
use bevy::window::{PrimaryWindow, Window};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// The size of the area that Bevy tells the input method to leave free, in
/// physical pixels. It starts at the position.
const IME_AREA: f32 = 10.;

/// What the game had set on the window, and which field has the input method.
#[derive(Default, Resource)]
pub(in crate::plugin) struct Settings {
    /// Restored once no text field has focus.
    saved: Option<Saved>,
    /// The text field that the input method writes into.
    pub active: Option<Session>,
}

struct Saved {
    window: Entity,
    ime: WindowIme,
}

/// The fields of [`Window`] for the input method.
#[derive(Clone, Copy, PartialEq)]
struct WindowIme {
    enabled: bool,
    position: Vec2,
}

impl WindowIme {
    fn of(window: &Window) -> Self {
        Self {
            enabled: window.ime_enabled,
            position: window.ime_position,
        }
    }

    /// Writes the fields if they differ, so that change detection sees real
    /// changes.
    fn set_on(self, mut window: Mut<Window>) {
        if Self::of(&window) != self {
            window.ime_enabled = self.enabled;
            window.ime_position = self.position;
        }
    }
}

impl Settings {
    /// What the window gets while `target` has focus.
    ///
    /// While the input method is off, the window has the position from before.
    /// Wayland forgets where the caret is when the input method is switched off,
    /// and Bevy passes on only a position that changes.
    fn wanted(&self, target: &TextTarget, window: &Window) -> WindowIme {
        if self.active.is_none()
            && let Some(saved) = &self.saved
        {
            return WindowIme {
                enabled: false,
                position: saved.ime.position,
            };
        }
        // The area ends at the bottom of the caret, so that the candidates of the
        // input method do not cover the text.
        let Rect { x, y, height, .. } = target.rect;
        WindowIme {
            enabled: true,
            position: Vec2::new(x, y + height - IME_AREA / window.scale_factor()),
        }
    }
}

/// Switches the input method on for the text field with focus, or gives the window
/// back what the game had set.
pub(in crate::plugin) fn apply(
    target: Option<Res<TextTarget>>,
    state: Res<State>,
    mut settings: ResMut<Settings>,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
) {
    if target.is_none() && settings.active.is_none() && settings.saved.is_none() {
        return;
    }
    let session = target
        .as_ref()
        .filter(|target| target.field.ime && !state.blurred && !state.lost_focus)
        .map(|target| target.session());
    // Between two fields the input method is off for a frame. It then drops what it
    // would still commit for the old one.
    settings.active = if settings.active.is_some() && settings.active != session {
        None
    } else {
        session
    };
    let Ok((entity, window)) = windows.single_mut() else {
        return;
    };
    if settings
        .saved
        .as_ref()
        .is_some_and(|saved| saved.window != entity)
    {
        settings.saved = None;
    }
    if let Some(target) = &target {
        settings.saved.get_or_insert(Saved {
            window: entity,
            ime: WindowIme::of(&window),
        });
        settings.wanted(target, &window).set_on(window);
    } else if let Some(saved) = settings.saved.take() {
        saved.ime.set_on(window);
    }
}

/// Sets on the window again what [`apply`] set.
///
/// Bevy's text widgets write the same fields in `PreUpdate`. Winit reads them in
/// `Last`.
pub(in crate::plugin::input) fn maintain(
    settings: Res<Settings>,
    target: Option<Res<TextTarget>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if let Some(saved) = &settings.saved
        && let Some(target) = target
        && let Ok(window) = windows.get_mut(saved.window)
    {
        settings.wanted(&target, &window).set_on(window);
    }
}
