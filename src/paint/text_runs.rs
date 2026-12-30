//! The glyph runs behind the text items of a display list, placed in pixels.

use super::{InlineKey, bytes, geometry};
use crate::{
    Rect,
    css::values::Color,
    layout::{DecorationLine, TextRun},
};

/// The glyph runs of one inline root, sorted by the text items that paint
/// them.
pub(crate) struct TextRuns<'a> {
    /// The runs with the layer each paints in, sorted by layer. Within a layer
    /// they are in the order of the lines.
    runs: Vec<(u32, PaintedRun<'a>)>,
}

impl<'a> TextRuns<'a> {
    /// Places the runs that an inline root lays out, each given with its layer.
    ///
    /// `origin` is that of the root's text items, in pixels. With `snaps`, the
    /// runs are put on whole pixels.
    ///
    /// `selected` is the selection of a text field: its rectangles, each with
    /// the index of its line and in CSS px from the root's border box, and the
    /// color of the glyphs in it.
    pub(crate) fn new(
        runs: impl Iterator<Item = (u32, TextRun<'a>)>,
        origin: (f32, f32),
        scale: f32,
        snaps: bool,
        selected: Option<(Vec<(usize, Rect)>, Color)>,
    ) -> TextRuns<'a> {
        let mut runs: Vec<(u32, PaintedRun<'a>)> = runs
            .map(|(layer, run)| {
                let line = run.line;
                let mut painted = PaintedRun::new(run, origin, scale, snaps);
                if let Some((rects, color)) = &selected {
                    painted.selected = Selected::on_line(rects, line, origin.0, scale, *color);
                }
                (layer, painted)
            })
            .collect();
        runs.sort_by_key(|&(layer, _)| layer);
        TextRuns { runs }
    }

    /// The runs of the text item with the key `key`, in the order of the
    /// lines.
    pub(crate) fn of(&self, key: InlineKey) -> impl Iterator<Item = &PaintedRun<'a>> {
        let start = self.runs.partition_point(|&(layer, _)| layer < key.layer);
        let end = self.runs.partition_point(|&(layer, _)| layer <= key.layer);
        self.runs[start..end].iter().map(|(_, run)| run)
    }
}

/// A glyph run as it paints, in pixels.
///
/// As in Chromium, a snapped run has its baseline on a whole pixel, while its
/// start along the baseline stays where it falls. Under a transform that is not
/// a translation by whole pixels, nothing is snapped.
pub(crate) struct PaintedRun<'a> {
    /// The glyphs, in CSS px. A glyph at `(x, y)` paints at `origin` plus
    /// `(x - glyph_run.offset(), y - glyph_run.baseline())` times `scale`, at
    /// the run's font size times `scale`.
    pub(crate) glyph_run: parley::GlyphRun<'a, u32>,
    /// Where the first glyph starts on the baseline, in pixels of the item's
    /// space. `y` is a whole number if the run is snapped.
    pub(crate) origin: (f32, f32),
    /// Pixels per CSS px.
    pub(crate) scale: f32,
    pub(crate) color: [u8; 4],
    /// The lines drawn along the text, that of the outermost decorating box
    /// first.
    pub(crate) decorations: Vec<PaintedDecoration>,
    /// The part of the run that is selected in a text field.
    pub(crate) selected: Option<Selected>,
}

/// A decoration line of a [`PaintedRun`].
pub(crate) struct PaintedDecoration {
    pub(crate) line: DecorationLine,
    pub(crate) color: [u8; 4],
    /// The line in pixels of the item's space, as long as the run's advance
    /// and at least 1 px thick. The top and the thickness are whole numbers if
    /// the run is snapped.
    pub(crate) rect: Rect,
}

/// The selected part of a [`PaintedRun`].
#[derive(Clone, Debug)]
pub(crate) struct Selected {
    /// The start and end along x of each selected span on the run's line, in
    /// pixels of the item's space.
    pub(crate) spans: Vec<(f32, f32)>,
    /// The color of the glyphs whose origins are in one of the spans.
    pub(crate) color: [u8; 4],
}

impl Selected {
    /// What `rects`, which are sorted by line, select on the line with the
    /// index `line`, if anything. `origin_x` is where the item starts along x,
    /// in pixels.
    fn on_line(
        rects: &[(usize, Rect)],
        line: usize,
        origin_x: f32,
        scale: f32,
        color: Color,
    ) -> Option<Selected> {
        let start = rects.partition_point(|&(index, _)| index < line);
        let spans: Vec<_> = rects[start..]
            .iter()
            .take_while(|&&(index, _)| index == line)
            .map(|(_, rect)| {
                (
                    origin_x + rect.x * scale,
                    origin_x + (rect.x + rect.width) * scale,
                )
            })
            .collect();
        (!spans.is_empty()).then(|| Selected {
            spans,
            color: bytes(color),
        })
    }
}

impl<'a> PaintedRun<'a> {
    /// Places `run` of an inline root whose border box starts at `(x, y)` in
    /// pixels.
    pub(crate) fn new(
        run: TextRun<'a>,
        (x, y): (f32, f32),
        scale: f32,
        snaps: bool,
    ) -> PaintedRun<'a> {
        let round = |value: f32| if snaps { geometry::round(value) } else { value };
        let (run_x, baseline) = run.origin();
        let origin = (x + run_x * scale, round(y + baseline * scale));
        let width = run.glyph_run.advance() * scale;
        let decorations = run
            .decorations
            .iter()
            .map(|decoration| {
                let rect = run.decoration_rect(decoration.line);
                PaintedDecoration {
                    line: decoration.line,
                    color: bytes(decoration.color),
                    rect: Rect {
                        x: origin.0,
                        y: round(origin.1 + (rect.y - baseline) * scale),
                        width,
                        height: round(rect.height * scale).max(1.0),
                    },
                }
            })
            .collect();
        PaintedRun {
            origin,
            scale,
            color: bytes(run.color),
            decorations,
            glyph_run: run.glyph_run,
            selected: None,
        }
    }
}
