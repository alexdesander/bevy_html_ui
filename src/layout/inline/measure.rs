//! Measuring: how large the content is at a given width, and the sizes of the
//! inline boxes it depends on.

use super::{Edge, EdgeSize, InlineLayout, lines::SLACK};
use crate::layout::style::extent;

/// What lines are broken for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::layout) enum Constraint {
    /// The narrowest lines the content can have.
    MinContent,
    /// The widest lines the content can have.
    MaxContent,
    /// A content box of this width, in CSS px.
    Width(f32),
}

impl Constraint {
    /// A width constraint, at least 0 and finite.
    pub(in crate::layout) fn width(width: f32) -> Constraint {
        Constraint::Width(extent(width))
    }

    /// The width that percentages refer to.
    pub(in crate::layout) fn basis(self) -> Option<f32> {
        match self {
            Constraint::Width(width) => Some(width),
            _ => None,
        }
    }
}

/// The size of the content at a constraint.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(in crate::layout) struct Measure {
    pub(in crate::layout) width: f32,
    pub(in crate::layout) height: f32,
    /// The baseline of the first line, from the top of the content box.
    pub(in crate::layout) first_baseline: Option<f32>,
    /// The baseline of the last line, from the top of the content box.
    pub(in crate::layout) last_baseline: Option<f32>,
}

/// How many measures an inline layout remembers.
const REMEMBERED: usize = 4;

/// The measures taken since the content or its styles last changed.
#[derive(Default)]
pub(super) struct MeasureCache {
    measured: [Option<(Constraint, Measure)>; REMEMBERED],
    /// The entry of `measured` that the next measure replaces.
    next: usize,
    /// The min-content and the max-content width. Each is taken with the
    /// inline boxes at their sizes for that constraint.
    pub(super) intrinsic: [Option<f32>; 2],
}

impl MeasureCache {
    /// The measure at `constraint`, if no other constraint was measured.
    pub(super) fn only_at(&self, constraint: Constraint) -> Option<Measure> {
        let mut measures = self.measured.iter().flatten();
        let &(at, measure) = measures.next()?;
        (at == constraint && measures.next().is_none()).then_some(measure)
    }
}

impl InlineLayout {
    /// Forgets the measures, as the sizes of the boxes inside or the styles
    /// they follow from changed.
    pub(in crate::layout) fn forget_measures(&mut self) {
        self.measures.measured = [None; REMEMBERED];
        self.measures.intrinsic = [None; 2];
    }

    /// The measure remembered for `constraint`, if any.
    pub(in crate::layout) fn measured(&self, constraint: Constraint) -> Option<Measure> {
        self.measures
            .measured
            .iter()
            .flatten()
            .find(|(at, _)| *at == constraint)
            .map(|(_, measure)| *measure)
    }

    /// Remembers `measure` for `constraint` in place of the oldest measure,
    /// unless one is remembered for it already.
    pub(in crate::layout) fn keep(&mut self, constraint: Constraint, measure: Measure) {
        if self.measured(constraint).is_some() {
            return;
        }
        let next = self.measures.next;
        self.measures.measured[next] = Some((constraint, measure));
        self.measures.next = (next + 1) % REMEMBERED;
    }

    /// Gives the inline boxes their `sizes`, one for each edge.
    ///
    /// The remembered measures stay: the sizes follow from the constraint
    /// that each was taken at.
    pub(in crate::layout) fn set_sizes(&mut self, sizes: &[EdgeSize]) {
        if self.box_index.len() != self.edges.len() {
            return;
        }
        for (edge, size) in sizes.iter().enumerate() {
            if self.sizes.get(edge) == Some(size) {
                continue;
            }
            let Some(&index) = self.box_index.get(edge) else {
                continue;
            };
            // `read_lines` gives boxes aligned to the line their height.
            let height = match self.line_aligned(edge) {
                Some(_) => 0.0,
                None => size.height,
            };
            self.shaped.layout.edit_inline_box(index, |inline_box| {
                inline_box.width = size.width;
                inline_box.height = height;
                inline_box.baseline = size.baseline;
            });
            if let Some(slot) = self.sizes.get_mut(edge) {
                *slot = *size;
            }
            self.broken = None;
            self.shaped.prepared = None;
        }
    }

    /// The width of the content at `constraint`, which is min-content or
    /// max-content. The inline boxes must have their sizes for it.
    pub(in crate::layout) fn intrinsic(&mut self, constraint: Constraint) -> f32 {
        let slot = usize::from(constraint == Constraint::MaxContent);
        if let Some(width) = self.measures.intrinsic[slot] {
            return width;
        }
        let widths = self.shaped.layout.calculate_content_widths();
        let width = extent(if slot == 0 { widths.min } else { widths.max });
        self.measures.intrinsic[slot] = Some(width);
        width
    }

    /// Takes both intrinsic widths at once, for a root without inline boxes.
    pub(super) fn take_intrinsic_widths(&mut self) {
        let widths = self.shaped.layout.calculate_content_widths();
        self.measures.intrinsic = [Some(extent(widths.min)), Some(extent(widths.max))];
    }

    /// The size and baselines of the lines as they are broken.
    pub(in crate::layout) fn measure_lines(&self) -> Measure {
        let mut measure = Measure::default();
        for (line, frame) in self.shaped.layout.lines().zip(&self.shaped.frames) {
            if !frame.counts {
                continue;
            }
            let metrics = line.metrics();
            measure.height = frame.top + frame.height;
            let baseline = metrics.baseline + frame.delta;
            measure.first_baseline.get_or_insert(baseline);
            measure.last_baseline = Some(baseline);
            measure.width = measure.width.max(metrics.advance - metrics.hanging_advance);
        }
        // Hanging white space fills the slack of its line. That must not make
        // the content overflow the box.
        if let Some(Constraint::Width(width)) = self.broken
            && measure.width <= width + 2.0 * SLACK
        {
            measure.width = measure.width.min(width);
        }
        measure
    }

    /// The alignment and height of the box `edge`, if it is an atomic inline
    /// aligned to the top or the bottom of its line.
    pub(super) fn line_aligned(&self, edge: usize) -> Option<LineAligned> {
        match self.edges.get(edge)? {
            Edge::Atomic { align, .. } if align.is_line_relative() => Some(LineAligned {
                to_bottom: *align == parley::VerticalAlign::BOTTOM,
                height: self.size(edge).height,
            }),
            _ => None,
        }
    }
}

/// An atomic inline aligned to the top or the bottom of its line.
#[derive(Clone, Copy, Default)]
pub(super) struct LineAligned {
    /// Whether it is aligned to the bottom, else to the top.
    pub(super) to_bottom: bool,
    pub(super) height: f32,
}
