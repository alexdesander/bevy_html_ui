//! The lines as layout last placed them, for paint and queries to read.
//!
//! Layout may break the lines for other widths after placing them, to measure
//! them. [`InlineLayout::restore`] brings the placed lines back.

use parley::Line;

#[cfg(test)]
use super::FRAGMENT_VISITS;
use super::{Constraint, EdgeSize, InlineLayout, lines::Frame};
use crate::{
    Owner,
    css::values::TextAlign,
    layout::{
        Rect,
        style::{paddings, style_of},
    },
    style::{ComputedStyle, Styles},
};

/// The box of a text node or inline element on one line, from the border box
/// of the inline root.
///
/// It is as tall as the ascent and descent of its font. For an element it
/// includes the padding and border.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Fragment {
    /// The span of the text or element.
    pub(crate) run: u32,
    pub(crate) rect: Rect,
}

/// The lines as layout last placed them.
#[derive(Default)]
pub(crate) struct Placed {
    /// What the lines were broken for, and their alignment. `None` before the
    /// first placing.
    pub(super) broken: Option<(Constraint, TextAlign)>,
    /// The sizes the inline boxes had.
    pub(super) sizes: Vec<EdgeSize>,
    pub(crate) fragments: Vec<Fragment>,
    /// The indices of `fragments`, sorted by node and then in line order. It
    /// finds the fragments of a node without a scan.
    pub(super) by_node: Vec<u32>,
    /// The baselines of the first and the last line, from the top of the
    /// root's border box.
    pub(in crate::layout) first_baseline: Option<f32>,
    pub(in crate::layout) last_baseline: Option<f32>,
    /// The height of the containing block, if definite.
    pub(super) height: Option<f32>,
    /// Where the content box is in the root's border box.
    pub(super) offset: (f32, f32),
    /// How far relatively positioned elements move each span. Empty without
    /// such an element.
    pub(super) shifts: Vec<(f32, f32)>,
    /// Where each line went.
    pub(super) frames: Vec<Frame>,
}

/// Where the content of an inline root goes, found by
/// [`InlineLayout::place`].
pub(in crate::layout) struct Placement {
    pub(super) fragments: Vec<Fragment>,
    pub(in crate::layout) boxes: Vec<PlacedBox>,
    /// See [`Placed::shifts`].
    pub(super) shifts: Vec<(f32, f32)>,
}

/// Where a box goes, from the content box of the inline root: the margin box
/// of an atomic inline, or the static position of an absolutely positioned
/// element.
pub(in crate::layout) struct PlacedBox {
    pub(in crate::layout) edge: usize,
    pub(in crate::layout) x: f32,
    pub(in crate::layout) y: f32,
}

/// The box that the lines of an inline root are placed in.
#[derive(Clone, Copy)]
pub(in crate::layout) struct PlacedIn {
    /// What the lines are broken for.
    pub(in crate::layout) constraint: Constraint,
    /// The height of the containing block, if definite.
    pub(in crate::layout) height: Option<f32>,
    /// Where the content box is in the root's border box.
    pub(in crate::layout) offset: (f32, f32),
}

impl InlineLayout {
    /// Notes the lines as placed in `container` with `align`: their
    /// `placement`, and the baselines of the first and the last line from the
    /// top of the root's border box.
    pub(in crate::layout) fn set_placed(
        &mut self,
        container: PlacedIn,
        align: TextAlign,
        placement: Placement,
        (first_baseline, last_baseline): (Option<f32>, Option<f32>),
    ) {
        let Placement {
            fragments, shifts, ..
        } = placement;
        self.placed = Placed {
            broken: Some((container.constraint, align)),
            sizes: self.sizes.clone(),
            by_node: self.by_node(&fragments),
            fragments,
            first_baseline,
            last_baseline,
            height: container.height,
            offset: container.offset,
            shifts,
            frames: self.shaped.frames.clone(),
        };
    }

    /// Breaks the lines as they were placed, if they were broken otherwise
    /// since. Returns whether it broke them.
    pub(in crate::layout) fn restore(&mut self) -> bool {
        let Some((constraint, align)) = self.placed.broken else {
            return false;
        };
        if self.broken == Some(constraint) && self.sizes == self.placed.sizes {
            return false;
        }
        let sizes = std::mem::take(&mut self.placed.sizes);
        self.set_sizes(&sizes);
        self.placed.sizes = sizes;
        let width = match constraint {
            Constraint::Width(width) => width,
            _ => self.intrinsic(constraint),
        };
        self.break_lines(constraint, width, align)
    }

    /// The indices of `fragments`, sorted by node and then in line order.
    pub(super) fn by_node(&self, fragments: &[Fragment]) -> Vec<u32> {
        let key = |index: &u32| {
            let fragment = fragments.get(*index as usize)?;
            self.span_node(fragment.run).map(Owner::key)
        };
        let mut by_node: Vec<u32> = (0..fragments.len() as u32).collect();
        by_node.sort_by_key(key);
        by_node
    }

    /// The fragments of the text node or inline element `node`, in line
    /// order.
    pub(crate) fn fragments_of(
        &self,
        node: impl Into<Owner>,
    ) -> impl DoubleEndedIterator<Item = &Fragment> {
        let placed = &self.placed;
        let key = |index: u32| {
            #[cfg(test)]
            FRAGMENT_VISITS.with(|visits| visits.set(visits.get() + 1));
            let fragment = placed.fragments.get(index as usize)?;
            self.span_node(fragment.run).map(Owner::key)
        };
        let wanted = Some(node.into().key());
        let start = placed.by_node.partition_point(|&index| key(index) < wanted);
        let end = placed
            .by_node
            .partition_point(|&index| key(index) <= wanted);
        placed.by_node[start..end].iter().filter_map(|&index| {
            #[cfg(test)]
            FRAGMENT_VISITS.with(|visits| visits.set(visits.get() + 1));
            placed.fragments.get(index as usize)
        })
    }

    /// The fragments of the span `span`, in line order.
    pub(crate) fn span_fragments(&self, span: u32) -> impl Iterator<Item = &Fragment> + '_ {
        let node = self.span_node(span);
        node.into_iter()
            .flat_map(|node| self.fragments_of(node))
            .filter(move |fragment| fragment.run == span)
    }

    /// The rectangles of the lines that count, in the root's border box. Each
    /// goes from where the content of its line starts to where it ends,
    /// without hanging white space, and is as tall as the line.
    pub(crate) fn line_boxes(&self) -> impl Iterator<Item = Rect> + '_ {
        let (left, top) = self.placed.offset;
        self.placed_lines()
            .filter(|(_, frame)| frame.counts)
            .map(move |(line, frame)| {
                let metrics = line.metrics();
                let start = metrics.offset + metrics.inline_min_coord;
                Rect {
                    x: left + start,
                    y: top + frame.top,
                    width: (frame.content_end - start).max(0.0),
                    height: frame.height,
                }
            })
    }

    /// The lines, each with where it was placed.
    pub(super) fn placed_lines(&self) -> impl Iterator<Item = (Line<'_, u32>, Frame)> + '_ {
        self.shaped
            .layout
            .lines()
            .zip(self.placed.frames.iter().copied())
    }

    /// The paddings that an inline element of `style` has in this root, in
    /// CSS px: top, right, bottom, left.
    pub(crate) fn paddings(&self, style: &ComputedStyle) -> [f32; 4] {
        let basis = self
            .placed
            .broken
            .and_then(|(constraint, _)| constraint.basis());
        let padding = paddings(style, Some(basis.unwrap_or(0.0)));
        [padding.top, padding.right, padding.bottom, padding.left]
    }

    /// The containing block that the element of `span` is for absolutely
    /// positioned boxes, in the root's border box.
    ///
    /// As in Chromium, it goes from the top left of the padding box on the
    /// first line of the element to the bottom right of that on its last.
    /// `None` if the element has no box on any line.
    pub(in crate::layout) fn padding_area(&self, span: u32, styles: &Styles) -> Option<Rect> {
        let node = self.span_node(span)?;
        let mut boxes = self
            .fragments_of(node)
            .filter(|fragment| fragment.run == span)
            .map(|fragment| fragment.rect);
        let first = boxes.next()?;
        let last = boxes.next_back().unwrap_or(first);
        let style = styles.of(node)?;
        let (starts, ends) = self.span_sides(span);
        let left = first.x + if starts { style.border_left_width } else { 0.0 };
        let top = first.y + style.border_top_width;
        let right = last.x + last.width - if ends { style.border_right_width } else { 0.0 };
        let bottom = last.y + last.height - style.border_bottom_width;
        Some(Rect {
            x: left,
            y: top,
            width: (right - left).max(0.0),
            height: (bottom - top).max(0.0),
        })
    }

    /// The computed style of the element or text of `span`.
    pub(super) fn span_style<'s>(&self, span: u32, styles: &'s Styles) -> &'s ComputedStyle {
        style_of(styles, self.span_node(span))
    }
}
