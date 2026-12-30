//! Text fields: where the caret and the selection are, and which place in the
//! text a point is at.
//!
//! An index here is a byte offset in the text of the field. parley's text has
//! an extra U+FFFC after each tab, for the box of the tab, so indices are
//! converted on the way in ([`InlineLayout::field_cursor`]) and on the way out
//! ([`InlineLayout::field_index`]).
//!
//! At a soft wrap, the end of one line and the start of the next have the same
//! index. The [`Affinity`] tells them apart: upstream is the end of the first
//! line, downstream the start of the second.

use parley::{
    Affinity, BreakReason, Cluster, Line,
    editing::{Cursor, Selection},
};

use super::{Constraint, InlineLayout, lines::SLACK};
use crate::{
    ControlKind,
    layout::{Rect, text::OBJECT},
};

impl InlineLayout {
    /// The rectangle of a caret `width` px wide before `index`, in the root's
    /// border box.
    pub(crate) fn caret(&self, index: usize, affinity: Affinity, width: f32) -> Option<Rect> {
        let (left, top) = self.placed.offset;
        let layout = &self.shaped.layout;
        let cursor = self.field_cursor(index, affinity);
        let (line, cluster) = self.caret_line(cursor);
        let frame = self.placed.frames.get(line)?;
        let metrics = layout.get(line)?.metrics();
        let line_top = metrics.block_min_coord.min(metrics.content_block_min_coord);
        let line_bottom = metrics.block_max_coord.max(metrics.content_block_max_coord);
        let mut x = metrics.offset;
        if let Some(cluster) = cluster {
            x = cluster.visual_offset()?;
            let after = cursor.index() == cluster.text_range().end;
            if after != cluster.is_rtl() {
                x += cluster.advance();
            }
        }
        // The caret of a textarea stays inside its line, also where white
        // space hangs past the end. A line that overflows counts whole.
        if self.field == Some(ControlKind::Textarea)
            && let Some((Constraint::Width(room), _)) = self.placed.broken
        {
            let end = if frame.content_end > room + 2.0 * SLACK {
                frame.content_end
            } else {
                room
            };
            x = x.min((end - width).max(0.0));
        }
        Some(Rect {
            x: left + x,
            y: top + frame.delta + line_top,
            width,
            height: line_bottom - line_top,
        })
    }

    /// The line that `cursor` is on, and the cluster beside it on that line.
    ///
    /// The cluster is looked up by its place in the text. The visual neighbor
    /// may be on another line in a right-to-left run.
    fn caret_line(&self, cursor: Cursor) -> (usize, Option<Cluster<'_, u32>>) {
        let layout = &self.shaped.layout;
        if cursor.affinity() == Affinity::Upstream
            && let Some(cluster) = cursor.upstream_cluster(layout)
            && !cluster.is_hard_line_break()
        {
            return (cluster.path().line_index(), Some(cluster));
        }
        if let Some(cluster) = cursor.downstream_cluster(layout) {
            return (cluster.path().line_index(), Some(cluster));
        }
        (layout.len().saturating_sub(1), None)
    }

    /// The rectangles of the text from `start` to `end`, in the root's border
    /// box, each with its line.
    pub(crate) fn selection_rects(&self, start: usize, end: usize) -> Vec<(usize, Rect)> {
        let (left, top) = self.placed.offset;
        // At a soft wrap, the first selected character comes after the wrap
        // and the last one before it.
        let selection = Selection::new(
            self.field_cursor(start, Affinity::Downstream),
            self.field_cursor(end, Affinity::Upstream),
        );
        let mut rects = Vec::new();
        selection.geometry_with(&self.shaped.layout, |rect, line| {
            if let Some(frame) = self.placed.frames.get(line) {
                rects.push((
                    line,
                    Rect {
                        x: left + rect.x0 as f32,
                        y: top + frame.delta + rect.y0 as f32,
                        width: (rect.x1 - rect.x0) as f32,
                        height: (rect.y1 - rect.y0) as f32,
                    },
                ));
            }
        });
        rects
    }

    /// The caret position nearest to the point `(x, y)` in the root's border
    /// box.
    pub(crate) fn index_at(&self, x: f32, y: f32) -> (usize, Affinity) {
        let (left, top) = self.placed.offset;
        let frames = &self.placed.frames;
        let line = frames
            .partition_point(|frame| frame.top <= y - top)
            .saturating_sub(1);
        let delta = frames.get(line).map_or(0.0, |frame| frame.delta);
        let layout = &self.shaped.layout;
        // Chromium takes the right side for a point exactly in the middle of
        // a glyph.
        let cursor = Cursor::from_point(layout, (x - left).next_up(), y - top - delta);
        // A point on a right-to-left line break can end up behind the break.
        if let Some(line) = layout.get(line)
            && line.break_reason() == BreakReason::Explicit
            && cursor.index() >= line.text_range().end
        {
            return self.edge_of_line(line, true);
        }
        let (index, affinity) = self.field_index(cursor);
        // The box of a tab follows its character, so the first half of the
        // box is before the tab.
        let before_tab = affinity == Affinity::Downstream
            && layout.inline_boxes().any(|tab| tab.index == cursor.index());
        (index - usize::from(before_tab), affinity)
    }

    /// The start or the end of the line that holds the caret at `index`, for
    /// Home and End.
    ///
    /// The affinity keeps the caret on that line at a soft wrap.
    pub(crate) fn line_edge(
        &self,
        index: usize,
        affinity: Affinity,
        end: bool,
    ) -> (usize, Affinity) {
        let cursor = self.field_cursor(index, affinity);
        match self.shaped.layout.get(self.caret_line(cursor).0) {
            Some(line) => self.edge_of_line(line, end),
            None => self.field_index(cursor),
        }
    }

    /// The start or the end of `line`. The end is before the line break if
    /// there is one.
    fn edge_of_line(&self, line: Line<'_, u32>, end: bool) -> (usize, Affinity) {
        let range = line.text_range();
        let (at, affinity) = if !end {
            (range.start, Affinity::Downstream)
        } else if line.break_reason() == BreakReason::Explicit {
            (range.end - 1, Affinity::Downstream)
        } else {
            (range.end, Affinity::Upstream)
        };
        self.field_index(Cursor::from_byte_index(&self.shaped.layout, at, affinity))
    }

    /// The caret position one line below (`down`) or above `caret`, nearest to
    /// `goal_x`. `None` on the last or the first line.
    ///
    /// An empty `goal_x` is set from the caret. The caller keeps it while the
    /// caret moves from line to line.
    pub(crate) fn adjacent_line(
        &self,
        caret: Rect,
        goal_x: &mut Option<f32>,
        down: bool,
    ) -> Option<(usize, Affinity)> {
        let (left, top) = self.placed.offset;
        let frames = &self.placed.frames;
        let y = caret.y + caret.height * 0.5 - top;
        let current = frames
            .partition_point(|frame| frame.top <= y)
            .checked_sub(1)?;
        let metrics = self.shaped.layout.get(current)?.metrics();
        let start = left + metrics.offset + metrics.inline_min_coord;
        // Chromium aims from the left edge of a caret centered on its place,
        // but not from before the line.
        let x = *goal_x.get_or_insert((caret.x - caret.width * 0.5).max(start));
        let line = frames.get(if down {
            current + 1
        } else {
            current.checked_sub(1)?
        })?;
        Some(self.index_at(x, top + line.top + line.height * 0.5))
    }

    /// The width of the content of the first line, in CSS px.
    pub(crate) fn line_width(&self) -> f32 {
        self.shaped
            .layout
            .lines()
            .next()
            .map_or(0.0, |line| line.metrics().advance)
    }

    /// The parley cursor before `index` in the text of the field.
    pub(super) fn field_cursor(&self, mut index: usize, affinity: Affinity) -> Cursor {
        for tab in self.shaped.layout.inline_boxes() {
            if tab.index > index {
                break;
            }
            index += OBJECT.len_utf8();
        }
        Cursor::from_byte_index(&self.shaped.layout, index, affinity)
    }

    /// Where `cursor` is in the text of the field.
    fn field_index(&self, cursor: Cursor) -> (usize, Affinity) {
        let tabs = self
            .shaped
            .layout
            .inline_boxes()
            .take_while(|tab| tab.index < cursor.index())
            .count();
        (cursor.index() - tabs * OBJECT.len_utf8(), cursor.affinity())
    }
}
