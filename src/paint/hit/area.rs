//! The area that hit testing tests for a point, in each space.

use crate::{
    Rect,
    paint::{
        Radii,
        geometry::{is_finite, scaled},
        stacking::Space,
    },
};

/// The area of one point in each space of a scene.
pub(super) struct Areas {
    document: Area,
    /// By space. `None` where nothing can be hit.
    spaces: Vec<Option<Area>>,
}

impl Areas {
    /// The areas of the point `(x, y)` of the document, in CSS px.
    pub(super) fn new(spaces: &[Space], x: f32, y: f32, scale: f32) -> Areas {
        let mut areas = Areas {
            document: Area(Rect {
                x,
                y,
                width: 1.0,
                height: 1.0,
            }),
            spaces: Vec::with_capacity(spaces.len()),
        };
        for space in spaces {
            // The space around it comes before it.
            let area = areas
                .get(space.parent)
                .and_then(|outer| outer.mapped_into(space, scale));
            areas.spaces.push(area);
        }
        areas
    }

    /// The area in `space`, or in the document.
    pub(super) fn get(&self, space: Option<u32>) -> Option<Area> {
        match space {
            None => Some(self.document),
            Some(space) => self.spaces.get(space as usize).copied().flatten(),
        }
    }
}

/// The rectangle that hit testing tests, in CSS px of one space.
///
/// In the document it is the square of 1 CSS px whose top left corner is the
/// point.
#[derive(Clone, Copy)]
pub(super) struct Area(Rect);

impl Area {
    /// The area in `space`, which is inside the one that this area is in. As
    /// in Chromium, it is the rectangle around the mapped area, in 64ths of a
    /// CSS px.
    fn mapped_into(self, space: &Space, scale: f32) -> Option<Area> {
        // An edge that should be exact can come out of the inverse off by a
        // rounding error.
        const SLACK: f32 = 0.01;
        space.absolute?;
        let bounds = space.local.inverse()?.bounds(scaled(self.0, scale));
        let round_down = |value: f32| (value / scale * 64.0 + SLACK).floor() / 64.0;
        let round_up = |value: f32| (value / scale * 64.0 - SLACK).ceil() / 64.0;
        let (x, y) = (round_down(bounds.x), round_down(bounds.y));
        let area = Rect {
            x,
            y,
            width: round_up(bounds.x + bounds.width) - x,
            height: round_up(bounds.y + bounds.height) - y,
        };
        is_finite(area).then_some(Area(area))
    }

    /// Whether the area overlaps `rect`. An empty rectangle overlaps nothing.
    pub(super) fn meets(self, rect: Rect) -> bool {
        let Area(area) = self;
        rect.width > 0.0
            && rect.height > 0.0
            && area.x < rect.x + rect.width
            && area.x + area.width > rect.x
            && area.y < rect.y + rect.height
            && area.y + area.height > rect.y
    }

    /// Whether the area overlaps `rect` with the corners `radii`.
    pub(super) fn meets_rounded(self, rect: Rect, radii: Radii) -> bool {
        if !self.meets(rect) {
            return false;
        }
        let Area(area) = self;
        let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
        // Each corner of the rectangle, and in which direction it points.
        let corners = [
            (radii.top_left, rect.x, rect.y, -1.0, -1.0),
            (radii.top_right, right, rect.y, 1.0, -1.0),
            (radii.bottom_right, right, bottom, 1.0, 1.0),
            (radii.bottom_left, rect.x, bottom, -1.0, 1.0),
        ];
        corners
            .iter()
            .all(|&([rx, ry], corner_x, corner_y, sign_x, sign_y)| {
                if rx <= 0.0 || ry <= 0.0 {
                    return true;
                }
                // The point of the area that is nearest to the center of the
                // corner's ellipse must be inside the ellipse, if it is in the
                // corner at all.
                let (center_x, center_y) = (corner_x - sign_x * rx, corner_y - sign_y * ry);
                let nearest_x = center_x.clamp(area.x, area.x + area.width);
                let nearest_y = center_y.clamp(area.y, area.y + area.height);
                let dx = (nearest_x - center_x) * sign_x;
                let dy = (nearest_y - center_y) * sign_y;
                dx <= 0.0 || dy <= 0.0 || (dx / rx).powi(2) + (dy / ry).powi(2) <= 1.0
            })
    }
}
