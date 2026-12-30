//! The contours of an outline as the pen draws them.

use std::ops::Range;

/// Contours of quadratic curves, with their points in em.
///
/// A contour is its start point, then the control and the end point of each
/// segment. A straight line has its end as its control point.
#[derive(Clone, Debug, Default)]
pub(super) struct Contours {
    /// The points of all contours.
    pub(super) points: Vec<[f32; 2]>,
    /// The index in `points` where each contour starts.
    starts: Vec<usize>,
    /// Whether the last contour takes further segments.
    open: bool,
}

impl Contours {
    pub(super) fn clear(&mut self) {
        self.points.clear();
        self.starts.clear();
        self.open = false;
    }

    /// Starts a contour at `start`. A move right after a move replaces it.
    pub(super) fn move_to(&mut self, start: [f32; 2]) {
        if self.last_is_empty() {
            *self.points.last_mut().unwrap() = start;
        } else {
            self.start(start);
        }
        self.open = true;
    }

    /// Makes sure that the last contour takes segments, and returns the
    /// position of the pen.
    ///
    /// After a close the pen is back at the start of the closed contour, and
    /// a new contour starts there.
    pub(super) fn pen(&mut self) -> [f32; 2] {
        if !self.open {
            let start = self
                .starts
                .last()
                .map_or([0.0; 2], |&start| self.points[start]);
            if !self.last_is_empty() {
                self.start(start);
            }
            self.open = true;
        }
        *self.points.last().unwrap()
    }

    /// Adds a segment to the last contour, which must be open.
    pub(super) fn segment(&mut self, control: [f32; 2], end: [f32; 2]) {
        self.points.extend([control, end]);
    }

    pub(super) fn close(&mut self) {
        self.open = false;
    }

    /// The number of segments of all contours.
    pub(super) fn segment_count(&self) -> usize {
        // Each contour has its start point and two points per segment.
        (self.points.len() - self.starts.len()) / 2
    }

    /// The points of all contours, without a move at the end that no segment
    /// follows.
    pub(super) fn used_points(&self) -> &[[f32; 2]] {
        &self.points[..self.points.len() - usize::from(self.last_is_empty())]
    }

    /// The range of points of each contour.
    pub(super) fn ranges(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        contour_ranges(&self.starts, self.points.len())
    }

    /// Calls `change` with the points of each contour.
    pub(super) fn for_each_mut(&mut self, mut change: impl FnMut(&mut [[f32; 2]])) {
        for range in contour_ranges(&self.starts, self.points.len()) {
            change(&mut self.points[range]);
        }
    }

    fn start(&mut self, point: [f32; 2]) {
        self.starts.push(self.points.len());
        self.points.push(point);
    }

    /// Whether the last contour has a start but no segments yet.
    fn last_is_empty(&self) -> bool {
        self.starts
            .last()
            .is_some_and(|&start| start + 1 == self.points.len())
    }
}

/// The range of points of each contour, given where each starts and where the
/// last one ends.
fn contour_ranges(starts: &[usize], end: usize) -> impl Iterator<Item = Range<usize>> + '_ {
    let ends = starts.iter().skip(1).copied().chain([end]);
    starts.iter().zip(ends).map(|(&start, end)| start..end)
}
