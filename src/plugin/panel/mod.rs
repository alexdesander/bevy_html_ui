//! Where a world panel is in the game's scene: a ray against it, and its place
//! on the screen.

#[cfg(test)]
mod tests;

use bevy::prelude::GlobalTransform;
use bevy_ecs::prelude::Component;
use glam::{Mat4, Vec2, Vec3};

/// Maps a point in the CSS px of a panel's document to clip space.
///
/// The point is `(x, y, 0, 1)`, with x to the right and y down. While this is on
/// a panel, the window of the input method opens at the caret.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct UiPanelProjection(pub Mat4);

/// The projection of a panel that shows the rectangle described at
/// [`panel_hit`].
pub fn panel_projection(
    clip_from_world: Mat4,
    panel: &GlobalTransform,
    size: Vec2,
    viewport: Vec2,
) -> UiPanelProjection {
    let axes = size * Vec2::new(1.0, -1.0);
    UiPanelProjection(
        clip_from_world
            * panel.to_matrix()
            * Mat4::from_translation((-0.5 * axes).extend(0.0))
            * Mat4::from_scale((axes / viewport).extend(1.0)),
    )
}

/// Where a ray meets the plane of a panel. The point can be beyond its edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelHit {
    /// CSS px from the top left of the document.
    pub position: Vec2,
    /// World units from the ray's origin.
    pub distance: f32,
    /// Whether the ray comes from the local +Z side.
    pub front: bool,
    /// Whether the point is on the rectangle or its edges.
    pub inside: bool,
}

/// Finds where a ray in world space hits a panel.
///
/// The panel is a rectangle of `size` in the local XY plane of the transform
/// `panel`, with its center at the origin. +X is right, +Y is up, and the front
/// faces +Z. The scale of the transform applies.
///
/// `viewport` is the size of the document, from
/// [`UiInstance::viewport_size`](super::UiInstance::viewport_size). The top left
/// of the rectangle is the document's zero, the bottom right is `viewport`.
///
/// `direction` need not be normalized. The result is `None` if the ray is
/// parallel to the panel or hits it behind its origin, or if the transform is
/// singular.
pub fn panel_hit(
    origin: Vec3,
    direction: Vec3,
    panel: &GlobalTransform,
    size: Vec2,
    viewport: Vec2,
) -> Option<PanelHit> {
    let inverse = panel.to_matrix().try_inverse()?;
    let origin = inverse.transform_point3(origin);
    // Normalized before the transformation, so that distances along the ray stay
    // in world units.
    let direction = inverse.transform_vector3(direction.try_normalize()?);
    if direction.z == 0.0 || size.min_element() <= 0.0 {
        return None;
    }
    let distance = -origin.z / direction.z;
    let point = (origin + direction * distance).truncate();
    let position = (Vec2::splat(0.5) + point * Vec2::new(1.0, -1.0) / size) * viewport;
    if distance < 0.0 || !distance.is_finite() || !position.is_finite() {
        return None;
    }
    Some(PanelHit {
        position,
        distance,
        front: direction.z < 0.0,
        inside: point.abs().cmple(size * 0.5).all(),
    })
}
