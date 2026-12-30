//! The focused text field, and where its caret is in the window.

use super::Session;
use crate::{
    ImeField, Rect,
    plugin::{
        UiDocument, UiInstance, UiPanelProjection,
        input::{UiKeyFocus, UiPointer},
        instance::Screen,
    },
};
use bevy_ecs::prelude::*;
use glam::{Vec2, Vec4};

/// The text field that gets what is typed. This resource exists while a text
/// field has focus in the document with key focus.
#[derive(Resource, Debug, PartialEq)]
pub(in crate::plugin) struct TextTarget {
    pub document: Entity,
    pub field: ImeField,
    pub value: String,
    /// The start and end of the selection, in UTF-16 units.
    pub selection: (usize, usize),
    /// The caret in logical pixels of the window.
    pub rect: Rect,
}

impl TextTarget {
    pub(in crate::plugin) fn session(&self) -> Session {
        (self.document, self.field.node, self.field.generation)
    }
}

/// Inserts, updates or removes the [`TextTarget`].
pub(in crate::plugin::input) fn update(
    mut commands: Commands,
    focus: Res<UiKeyFocus>,
    pointer: Res<UiPointer>,
    screen: Res<Screen>,
    documents: Query<(&UiDocument, &UiInstance, Option<&UiPanelProjection>)>,
    mut last: Local<Option<Rect>>,
    previous: Option<Res<TextTarget>>,
) {
    let target = focus.document().and_then(|entity| {
        let (document, instance, projection) = documents.get(entity).ok()?;
        if !document.visible || instance.state.first_show {
            return None;
        }
        let field = instance.ime_field()?;
        let rect = if document.is_panel() {
            // Without a projection nobody knows where the caret is. The pointer is
            // probably near it.
            let size = screen.size.as_vec2() / screen.scale;
            projection
                .and_then(|projection| project(projection, field.caret, size))
                .or_else(|| pointer.position.map(point_rect))
                .or(*last)
                .unwrap_or_else(|| point_rect(size * 0.5))
        } else {
            scaled(field.caret, instance.viewport().scale / screen.scale)
        };
        *last = Some(rect);
        Some(TextTarget {
            document: entity,
            field,
            value: instance.dom().value(field.node)?,
            selection: instance.dom().selection_range(field.node)?,
            rect,
        })
    });
    if previous.as_deref() != target.as_ref() {
        if let Some(target) = target {
            commands.insert_resource(target);
        } else {
            commands.remove_resource::<TextTarget>();
        }
    }
}

/// Where `caret`, in CSS px of a panel, is in a window of `size`. `None` if a part
/// of it is behind the camera.
fn project(projection: &UiPanelProjection, caret: Rect, size: Vec2) -> Option<Rect> {
    let mut min = Vec2::INFINITY;
    let mut max = Vec2::NEG_INFINITY;
    for x in [caret.x, caret.x + caret.width] {
        for y in [caret.y, caret.y + caret.height] {
            let clip = projection.0 * Vec4::new(x, y, 0., 1.);
            let pixel = (Vec2::new(clip.x, -clip.y) / clip.w + 1.) * 0.5 * size;
            if clip.w <= 0. || !pixel.is_finite() {
                return None;
            }
            min = min.min(pixel);
            max = max.max(pixel);
        }
    }
    Some(Rect {
        x: min.x,
        y: min.y,
        width: max.x - min.x,
        height: max.y - min.y,
    })
}

fn scaled(rect: Rect, scale: f32) -> Rect {
    Rect {
        x: rect.x * scale,
        y: rect.y * scale,
        width: rect.width * scale,
        height: rect.height * scale,
    }
}

/// A rectangle of one pixel at `point`.
fn point_rect(point: Vec2) -> Rect {
    Rect {
        x: point.x,
        y: point.y,
        width: 1.,
        height: 1.,
    }
}
