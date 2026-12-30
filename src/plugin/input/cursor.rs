//! The cursor icon of the window.

use super::window_pointer;
use crate::{Cursor, plugin::UiInstance};
use bevy::window::{CursorGrabMode, CursorIcon, CursorOptions, PrimaryWindow, SystemCursorIcon};
use bevy_ecs::prelude::*;

/// The cursor of the window where no document has the pointer.
///
/// Over a document, the `cursor` property of the element under the pointer
/// decides.
#[derive(Resource, Default, Debug)]
pub struct UiCursor {
    /// The cursor where no document has the pointer. The default is the arrow.
    pub fallback: SystemCursorIcon,
    /// The icon that was wanted last. `Some(None)` is a hidden cursor.
    applied: Option<Option<SystemCursorIcon>>,
}

impl UiCursor {
    /// The icon that was wanted last. `Some(None)` is a hidden cursor.
    #[cfg(test)]
    pub(in crate::plugin) fn applied(&self) -> Option<Option<SystemCursorIcon>> {
        self.applied
    }
}

/// Sets the cursor of the window.
pub(super) fn apply_cursor(
    world: &mut World,
    windows: &mut QueryState<Entity, With<PrimaryWindow>>,
) {
    let over = window_pointer(world).and_then(|(entity, place)| {
        Some(world.get::<UiInstance>(entity)?.cursor_at(place.x, place.y))
    });
    let mut cursor = world.resource_mut::<UiCursor>();
    let wanted = over.map_or(Some(cursor.fallback), cursor_icon);
    let applied = cursor.applied;
    if applied != Some(wanted) {
        cursor.applied = Some(wanted);
    }
    let Ok(window) = windows.single(world) else {
        return;
    };
    // Bevy's `CursorIconPlugin` sets its icon in every frame. Where no document has
    // the pointer, it may keep it.
    if let Some(icon) = wanted
        && (over.is_some() || applied != Some(wanted))
        && world
            .get::<CursorIcon>(window)
            .and_then(CursorIcon::as_system)
            != Some(&icon)
    {
        world.entity_mut(window).insert(CursorIcon::System(icon));
    }
    // Only a cursor that this system hid is shown again.
    if let Some(mut options) = world.get_mut::<CursorOptions>(window)
        && options.grab_mode != CursorGrabMode::Locked
        && (wanted.is_none() || applied == Some(None))
        && options.visible != wanted.is_some()
    {
        options.visible = wanted.is_some();
    }
}

/// The icon for a value of `cursor`, or `None` for a hidden cursor.
pub(in crate::plugin) fn cursor_icon(cursor: Cursor) -> Option<SystemCursorIcon> {
    Some(match cursor {
        Cursor::Auto | Cursor::Default => SystemCursorIcon::Default,
        Cursor::None => return None,
        Cursor::ContextMenu => SystemCursorIcon::ContextMenu,
        Cursor::Help => SystemCursorIcon::Help,
        Cursor::Pointer => SystemCursorIcon::Pointer,
        Cursor::Progress => SystemCursorIcon::Progress,
        Cursor::Wait => SystemCursorIcon::Wait,
        Cursor::Cell => SystemCursorIcon::Cell,
        Cursor::Crosshair => SystemCursorIcon::Crosshair,
        Cursor::Text => SystemCursorIcon::Text,
        Cursor::VerticalText => SystemCursorIcon::VerticalText,
        Cursor::Alias => SystemCursorIcon::Alias,
        Cursor::Copy => SystemCursorIcon::Copy,
        Cursor::Move => SystemCursorIcon::Move,
        Cursor::NoDrop => SystemCursorIcon::NoDrop,
        Cursor::NotAllowed => SystemCursorIcon::NotAllowed,
        Cursor::Grab => SystemCursorIcon::Grab,
        Cursor::Grabbing => SystemCursorIcon::Grabbing,
        Cursor::EResize => SystemCursorIcon::EResize,
        Cursor::NResize => SystemCursorIcon::NResize,
        Cursor::NeResize => SystemCursorIcon::NeResize,
        Cursor::NwResize => SystemCursorIcon::NwResize,
        Cursor::SResize => SystemCursorIcon::SResize,
        Cursor::SeResize => SystemCursorIcon::SeResize,
        Cursor::SwResize => SystemCursorIcon::SwResize,
        Cursor::WResize => SystemCursorIcon::WResize,
        Cursor::EwResize => SystemCursorIcon::EwResize,
        Cursor::NsResize => SystemCursorIcon::NsResize,
        Cursor::NeswResize => SystemCursorIcon::NeswResize,
        Cursor::NwseResize => SystemCursorIcon::NwseResize,
        Cursor::ColResize => SystemCursorIcon::ColResize,
        Cursor::RowResize => SystemCursorIcon::RowResize,
        Cursor::AllScroll => SystemCursorIcon::AllScroll,
        Cursor::ZoomIn => SystemCursorIcon::ZoomIn,
        Cursor::ZoomOut => SystemCursorIcon::ZoomOut,
    })
}
