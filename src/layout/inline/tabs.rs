//! Preserved tabs. A tab ends at the next tab stop, so its width follows from
//! where the line puts it.

use parley::PositionedLayoutItem;

use super::{Constraint, Edge, EdgeSize, InlineLayout, spans::Span};
use crate::css::values::WhiteSpace;

/// How many spaces apart the tab stops are.
const STOP_SPACES: f32 = 8.0;

impl InlineLayout {
    /// The width of a tab that starts `x` px from the start of its line: the
    /// way to the next tab stop, at least half a space.
    pub(super) fn tab_width(&self, x: f32) -> f32 {
        let interval = STOP_SPACES * self.space;
        let mut width = interval - x.rem_euclid(interval);
        if width < self.space / 2.0 {
            width += interval;
        }
        if width.is_finite() { width } else { 0.0 }
    }

    /// Takes the widths off all tabs, and returns the width to break the
    /// lines at for `constraint`, which was `width`.
    ///
    /// The tabs then settle from no width, so that where they end follows
    /// from the constraint alone and not from earlier breaks.
    pub(super) fn reset_tabs(&mut self, constraint: Constraint, width: f32) -> f32 {
        let mut sizes = self.sizes.clone();
        for (size, edge) in sizes.iter_mut().zip(&self.edges) {
            if matches!(edge, Edge::Tab(_)) {
                *size = EdgeSize::default();
            }
        }
        if sizes == self.sizes {
            return width;
        }
        self.set_sizes(&sizes);
        self.width_with_tabs(constraint, width)
    }

    /// The width to break the lines at for `constraint`, which was `width`,
    /// after the widths of tabs changed: they are part of the intrinsic
    /// widths.
    pub(super) fn width_with_tabs(&mut self, constraint: Constraint, width: f32) -> f32 {
        if matches!(constraint, Constraint::Width(_)) {
            return width;
        }
        self.measures.intrinsic = [None; 2];
        self.intrinsic(constraint)
    }

    /// Makes each tab as wide as [`tab_width`](Self::tab_width) says for its
    /// place on its line. Returns whether a width changed.
    ///
    /// In a line that wraps and is `available` wide, a tab goes no further
    /// than the end of the line, past which it hangs.
    pub(super) fn set_tab_widths(&mut self, available: Option<f32>) -> bool {
        if self.space <= 0.0 || self.box_index.len() != self.edges.len() {
            return false;
        }
        let mut changes = Vec::new();
        for line in self.shaped.layout.lines() {
            let metrics = line.metrics();
            let start = metrics.offset + metrics.inline_min_coord;
            // How far the new widths move what follows on the line.
            let mut shift = 0.0;
            for item in line.items() {
                let PositionedLayoutItem::InlineBox(inline_box) = item else {
                    continue;
                };
                let edge = inline_box.id as usize;
                let Some(&Edge::Tab(span)) = self.edges.get(edge) else {
                    continue;
                };
                let x = inline_box.x - start + shift;
                let mut width = self.tab_width(x);
                if let Some(available) = available.filter(|_| self.wraps(span)) {
                    width = width.min((available - x).max(0.0));
                }
                if width != inline_box.width {
                    changes.push((edge, width));
                }
                shift += width - inline_box.width;
            }
        }
        for &(edge, width) in &changes {
            self.shaped
                .layout
                .edit_inline_box(self.box_index[edge], |inline_box| inline_box.width = width);
            if let Some(size) = self.sizes.get_mut(edge) {
                size.width = width;
            }
        }
        !changes.is_empty()
    }

    /// Whether the text of `span`, which preserves tabs, wraps at them.
    fn wraps(&self, span: u32) -> bool {
        matches!(
            self.span(span),
            Some(Span::Text {
                white_space: WhiteSpace::PreWrap,
                ..
            })
        )
    }
}
