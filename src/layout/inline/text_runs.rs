//! The glyph runs of the text, as paint draws them.

use parley::{GlyphRun, PositionedLayoutItem};

use super::{
    Constraint, InlineLayout,
    decorations::{Decoration, DecorationLine},
    spans::Span,
};
use crate::{css::values::Color, layout::Rect};

#[cfg(test)]
thread_local! {
    /// How many fragments [`InlineLayout::fragments_of`] looked at on this
    /// thread.
    pub(in crate::layout) static FRAGMENT_VISITS: std::cell::Cell<u64> =
        const { std::cell::Cell::new(0) };
    /// How many line items [`InlineLayout::text_runs`] looked at on this
    /// thread.
    pub(crate) static RUN_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// A glyph run of the text, from [`InlineLayout::text_runs`].
pub(crate) struct TextRun<'a> {
    /// The index of its line.
    pub(crate) line: usize,
    /// The glyphs, placed in parley's coordinates.
    pub(crate) glyph_run: GlyphRun<'a, u32>,
    /// What to add to parley's coordinates to get those of the root's border
    /// box, in CSS px.
    pub(crate) offset: (f32, f32),
    pub(crate) color: Color,
    /// The lines drawn through it, those of the outermost element first.
    pub(crate) decorations: &'a [Decoration],
}

impl TextRun<'_> {
    /// Where its first glyph starts on the baseline, in the root's border
    /// box.
    pub(crate) fn origin(&self) -> (f32, f32) {
        (
            self.offset.0 + self.glyph_run.offset(),
            self.offset.1 + self.glyph_run.baseline(),
        )
    }

    /// The rectangle of the decoration `line` of this run, in the root's
    /// border box. The font says how thick it is and where it goes.
    pub(crate) fn decoration_rect(&self, line: DecorationLine) -> Rect {
        let metrics = self.glyph_run.run().font_metrics();
        // The offset goes up from the baseline to the top edge of the line.
        let (offset, size) = match line {
            DecorationLine::Underline => (metrics.underline_offset, metrics.underline_size),
            DecorationLine::LineThrough => {
                (metrics.strikethrough_offset, metrics.strikethrough_size)
            }
        };
        let (x, baseline) = self.origin();
        Rect {
            x,
            y: baseline - offset,
            width: self.glyph_run.advance(),
            height: size,
        }
    }
}

impl InlineLayout {
    /// The visible glyph runs of the text in line order, each with the layer
    /// it paints in.
    ///
    /// Characters that the walk added for its own purposes are left out: the
    /// marks, the copies beside edge boxes, tabs and line separators. One pass
    /// over the lines gives the runs of all layers.
    pub(crate) fn text_runs(&self) -> impl Iterator<Item = (u32, TextRun<'_>)> + '_ {
        let (left, top) = self.placed.offset;
        self.placed_lines()
            .enumerate()
            .flat_map(move |(line_index, (line, frame))| {
                line.items().filter_map(move |item| {
                    #[cfg(test)]
                    RUN_VISITS.with(|visits| visits.set(visits.get() + 1));
                    let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                        return None;
                    };
                    let span = glyph_run.style().brush;
                    if !self.is_shown_text(&glyph_run) {
                        return None;
                    }
                    let run = self.run(span).filter(|run| run.visible)?;
                    let layer = *self.layers.of_span.get(span as usize)?;
                    let shift = self.placed.shifts.get(span as usize);
                    let (dx, dy) = shift.copied().unwrap_or_default();
                    let text_run = TextRun {
                        line: line_index,
                        offset: (left + dx, top + frame.delta + dy),
                        color: run.color,
                        decorations: &run.decorations,
                        glyph_run,
                    };
                    Some((layer, text_run))
                })
            })
    }

    /// Whether `glyph_run` is text of the document, not something the walk
    /// added.
    fn is_shown_text(&self, glyph_run: &GlyphRun<'_, u32>) -> bool {
        // The copies and the tabs have font size 0.
        if glyph_run.run().font_size() == 0.0 {
            return false;
        }
        match self.span(glyph_run.style().brush) {
            Some(Span::Text { .. }) => true,
            // Past the span limit, text sits in the span of its element.
            Some(Span::Root | Span::Element { .. }) => self.crowded && glyph_run.advance() > 0.0,
            Some(Span::Br { .. }) | None => false,
        }
    }

    /// The characters of `glyph_run`.
    pub(crate) fn run_text(&self, glyph_run: &GlyphRun<'_, u32>) -> String {
        let style = glyph_run.style_index();
        glyph_run
            .run()
            .clusters()
            .filter(|cluster| cluster.style_index() == style)
            .filter_map(|cluster| self.shaped.text.get(cluster.text_range()))
            .collect()
    }

    /// Passes to `word` all that [`text_runs`](Self::text_runs) follows from.
    /// Two layouts that pass the same words paint the same text.
    ///
    /// That is: what was shaped, how the lines were broken and placed, the
    /// sizes of the boxes on them, how far each span moves, and how it paints.
    pub(crate) fn digest(&self, word: &mut impl FnMut(u64)) {
        let float = |value: f32| u64::from(value.to_bits());
        word(self.shaped.hash);
        if let Some((constraint, align)) = self.placed.broken {
            let width = match constraint {
                Constraint::MinContent => -1.0,
                Constraint::MaxContent => -2.0,
                Constraint::Width(width) => width,
            };
            word(float(width));
            word(align as u64);
        }
        word(float(self.placed.offset.0));
        word(float(self.placed.offset.1));
        for (line, frame) in self.placed_lines() {
            let range = line.text_range();
            let metrics = line.metrics();
            word(range.start as u64);
            word(range.end as u64);
            for value in [metrics.offset, metrics.baseline, frame.delta] {
                word(float(value));
            }
        }
        for size in &self.placed.sizes {
            for value in [size.width, size.height, size.baseline.unwrap_or(-1.0)] {
                word(float(value));
            }
        }
        for &(x, y) in &self.placed.shifts {
            word(float(x));
            word(float(y));
        }
        let color = |color: Color| match color {
            Color::Rgba { r, g, b, a } => u64::from(u32::from_le_bytes([r, g, b, a])),
            Color::CurrentColor => u64::MAX,
        };
        for run in &self.runs {
            word(color(run.color) << 1 | u64::from(run.visible));
            word(run.decorations.len() as u64);
            for decoration in &run.decorations {
                word(color(decoration.color) << 1 | decoration.line as u64);
            }
        }
    }
}
