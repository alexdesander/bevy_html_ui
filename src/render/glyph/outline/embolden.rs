//! Synthetic bold: moves the edges of an outline outwards, as FreeType's
//! `FT_Outline_EmboldenXY` does.

use super::{builder::in_range, contours::Contours};

/// The cosine of the sharpest turn, about 160 degrees, at which a point still
/// moves.
const SHARPEST_TURN: f64 = -0.9375;

/// Moves the edges of every contour `strength` em outwards, in x and y.
///
/// Control points move like end points, each along the bisector of its two
/// edges. "Outwards" follows the orientation of the whole outline, so strokes
/// grow and counters shrink whichever way the font winds its contours.
///
/// Returns whether the result is within the limits. If not, the points are of
/// no use and must be replaced.
pub(super) fn embolden(contours: &mut Contours, strength: [f32; 2]) -> bool {
    let area = doubled_area(contours);
    if area == 0.0 || !area.is_finite() {
        return false;
    }
    let clockwise = area < 0.0;
    let strength = strength.map(f64::from);
    contours.for_each_mut(|points| embolden_contour(points, strength, clockwise));
    contours
        .points
        .as_flattened()
        .iter()
        .all(|&value| in_range(value))
}

/// Twice the signed area of the polygons through all points.
///
/// It is positive when outer contours run counter-clockwise, as in CFF, and
/// negative when they run clockwise, as in glyf.
fn doubled_area(contours: &Contours) -> f64 {
    let mut area = 0.0f64;
    for range in contours.ranges() {
        let contour = &contours.points[range];
        let mut previous = contour[contour.len() - 1].map(f64::from);
        for point in contour {
            let point = point.map(f64::from);
            area += previous[0] * point[1] - point[0] * previous[1];
            previous = point;
        }
    }
    area
}

/// An edge between two points that differ.
#[derive(Clone, Copy)]
struct Edge {
    /// Its direction, of length 1.
    direction: [f64; 2],
    length: f64,
}

impl Edge {
    /// The edge between two points, or `None` if they are the same.
    fn between(from: [f32; 2], to: [f32; 2]) -> Option<Self> {
        let edge = [0, 1].map(|axis| f64::from(to[axis]) - f64::from(from[axis]));
        let length = edge[0].hypot(edge[1]);
        (length != 0.0).then(|| Self {
            direction: edge.map(|value| value / length),
            length,
        })
    }
}

/// Moves the edges of one closed contour `strength` em outwards.
///
/// This is the algorithm of FreeType's `FT_Outline_EmboldenXY` without its
/// translation, so the contour grows evenly on every side. Repeated points
/// move together.
fn embolden_contour(points: &mut [[f32; 2]], strength: [f64; 2], clockwise: bool) {
    // A contour has at least its start point.
    let last = points.len() - 1;
    let next = |index: usize| if index < last { index + 1 } else { 0 };
    // `ahead` walks the points. `pending` is the first point that has not
    // moved yet, and moves once the edge out of it is known.
    let (mut pending, mut ahead) = (last, 0);
    let mut incoming: Option<Edge> = None;
    // The first point that moved, with the edge into it as it was before. The
    // walk ends there.
    let mut first_moved: Option<(usize, Edge)> = None;
    while ahead != pending && first_moved.is_none_or(|(first, _)| pending != first) {
        let outgoing = match first_moved {
            Some((first, edge)) if ahead == first => edge,
            _ => match Edge::between(points[pending], points[ahead]) {
                Some(edge) => edge,
                None => {
                    ahead = next(ahead);
                    continue;
                }
            },
        };
        if let Some(incoming) = incoming {
            first_moved.get_or_insert((pending, incoming));
            let shift = shift(incoming, outgoing, strength, clockwise);
            while pending != ahead {
                for axis in 0..2 {
                    points[pending][axis] = (f64::from(points[pending][axis]) + shift[axis]) as f32;
                }
                pending = next(pending);
            }
        } else {
            pending = ahead;
        }
        incoming = Some(outgoing);
        ahead = next(ahead);
    }
}

/// How far the point between two edges moves, so that both edges move
/// `strength` outwards.
///
/// A sharp turn leaves its point in place, and a short edge limits the move,
/// so that small features do not fold over.
fn shift(incoming: Edge, outgoing: Edge, strength: [f64; 2], clockwise: bool) -> [f64; 2] {
    let (into, out) = (incoming.direction, outgoing.direction);
    let cosine = into[0] * out[0] + into[1] * out[1];
    if cosine <= SHARPEST_TURN {
        return [0.0; 2];
    }
    // The bisector of the outward normals of the two edges, whose length
    // along a normal is `reach`.
    let reach = cosine + 1.0;
    let mut bisector = [into[1] + out[1], into[0] + out[0]];
    let mut turn = out[0] * into[1] - out[1] * into[0];
    if clockwise {
        bisector[0] = -bisector[0];
        turn = -turn;
    } else {
        bisector[1] = -bisector[1];
    }
    let shortest = incoming.length.min(outgoing.length);
    [0, 1].map(|axis| {
        let scale = if strength[axis] * turn <= shortest * reach {
            strength[axis] / reach
        } else {
            shortest / turn
        };
        bisector[axis] * scale
    })
}
