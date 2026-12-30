//! Lines: breaks the shaped text for a width, and notes where each line goes
//! and what is on it.
//!
//! parley measures the glyphs of an item each time it is asked for it. So the
//! items are read once after breaking, into [`Frame`]s and [`LineItem`]s, and
//! measuring and placing read those.

use parley::{Alignment, AlignmentOptions, BreakReason, GlyphRun, PositionedLayoutItem};

use super::{
    Constraint, ContentSource, Edge, InlineLayout, measure::LineAligned, place::FontExtent,
    spans::Span,
};
use crate::{
    css::values::{LengthPercentage, LengthPercentageAuto, LengthPercentageNone, TextAlign},
    layout::{
        BoxId, BoxKind, BoxTree,
        style::{borders, extent, margin, paddings, style_of},
    },
    style::{ComputedStyle, Styles},
};

/// How far lines may go past their width, in CSS px. A width computed from
/// the content itself then holds the content despite rounding.
pub(super) const SLACK: f32 = 1.0 / 256.0;

/// How often lines are broken again, at most, for the widths of their tabs.
const TAB_PASSES: usize = 16;

/// Where a line goes, from the top of the content box.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Frame {
    /// Whether the line counts. A line that does not takes no height.
    pub(super) counts: bool,
    pub(super) top: f32,
    pub(super) height: f32,
    /// What to add to a y coordinate of parley's on this line.
    pub(super) delta: f32,
    /// Where its content ends, without the white space that hangs.
    pub(super) content_end: f32,
    /// How many of the line items are on it.
    pub(super) items: usize,
}

/// What parley put on a line. The y coordinates are parley's: a [`Frame`]
/// says how to move them.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum LineItem {
    Run(LineRun),
    Box(LineBox),
}

/// A glyph run on a line.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct LineRun {
    pub(super) span: u32,
    pub(super) left: f32,
    pub(super) advance: f32,
    pub(super) baseline: f32,
    pub(super) font: FontExtent,
}

impl LineRun {
    fn read(run: &GlyphRun<'_, u32>) -> LineRun {
        let font = run.span_metrics();
        LineRun {
            span: run.style().brush,
            left: run.offset(),
            advance: run.advance(),
            baseline: run.baseline(),
            font: FontExtent {
                ascent: font.ascent,
                descent: font.descent,
            },
        }
    }
}

/// An inline box on a line, by its top left corner.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct LineBox {
    pub(super) edge: usize,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
}

impl InlineLayout {
    /// Whether the lines are broken for `constraint` with the inline boxes at
    /// their sizes for it. A change of a size by
    /// [`set_sizes`](Self::set_sizes) makes this false.
    pub(in crate::layout) fn is_broken_for(&self, constraint: Constraint) -> bool {
        self.broken == Some(constraint)
    }

    /// Breaks the lines for `constraint`, `width` wide and aligned by
    /// `align`. Returns false if they were broken for it already.
    pub(in crate::layout) fn break_lines(
        &mut self,
        constraint: Constraint,
        width: f32,
        align: TextAlign,
    ) -> bool {
        if self.is_broken_for(constraint) {
            return false;
        }
        // Lines broken ahead of time serve only for the same width and
        // alignment.
        if let Some((prepared, alignment)) = self.shaped.prepared.take()
            && constraint == Constraint::Width(prepared)
            && align == alignment
        {
            self.broken = Some(constraint);
            return true;
        }
        self.shaped
            .layout
            .set_alignment(alignment(align), AlignmentOptions::default());
        self.break_to_width(constraint, width);
        self.broken = Some(constraint);
        self.read_lines();
        true
    }

    /// Breaks the lines `width` wide, and again until the tabs have settled.
    ///
    /// Tabs take their widths from where the lines put them, and the widths
    /// move the lines. Each pass settles at least the first line that is
    /// still off.
    fn break_to_width(&mut self, constraint: Constraint, mut width: f32) {
        if self.has_tabs() {
            width = self.reset_tabs(constraint, width);
        }
        for pass in 0..=TAB_PASSES {
            let limit = if width.is_finite() {
                width.max(0.0) + SLACK
            } else {
                0.0
            };
            self.shaped.layout.break_all_lines(Some(limit));
            let available = match constraint {
                Constraint::Width(width) => Some(width),
                // At the min-content width every tab that wraps ends its line.
                Constraint::MinContent => Some(0.0),
                Constraint::MaxContent => None,
            };
            if pass == TAB_PASSES || !self.set_tab_widths(available) {
                break;
            }
            width = self.width_with_tabs(constraint, width);
        }
    }

    /// Fills the frames and line items from the broken lines.
    ///
    /// parley rounds the top and the bottom of each line, and the heights of
    /// the boxes aligned to those. Chromium does not. So the lines stack here
    /// by their own heights. The aligned boxes, which parley has without
    /// height, are placed here too.
    fn read_lines(&mut self) {
        let mut frames = std::mem::take(&mut self.shaped.frames);
        let mut items = std::mem::take(&mut self.shaped.line_items);
        frames.clear();
        items.clear();
        let mut top = 0.0;
        for line in self.shaped.layout.lines() {
            let frame = self.read_line(&line, top, &mut items);
            top += frame.height;
            frames.push(frame);
        }
        self.shaped.frames = frames;
        self.shaped.line_items = items;
    }

    /// Appends what is on `line`, which starts at `top`, to `items`. Returns
    /// where the line goes.
    ///
    /// A line takes height only if something on it counts: text, an atomic
    /// inline, an element with a margin, border or padding, or a forced
    /// break. Any other line has zero height (CSS 2 section 9.4.2).
    fn read_line(
        &self,
        line: &parley::Line<'_, u32>,
        top: f32,
        items: &mut Vec<LineItem>,
    ) -> Frame {
        let metrics = line.metrics();
        // The line of a text field counts even without text, so that its
        // caret stands where the text would.
        let mut counts = line.break_reason() == BreakReason::Explicit || self.field.is_some();
        let mut end = metrics.offset + metrics.inline_min_coord;
        let first = items.len();
        // The first of the tallest boxes aligned to the top or the bottom.
        let mut tallest = LineAligned::default();
        for item in line.items() {
            match item {
                PositionedLayoutItem::GlyphRun(run) => {
                    let run = LineRun::read(&run);
                    end = end.max(run.left + run.advance);
                    counts |= self.run_counts(&run);
                    items.push(LineItem::Run(run));
                }
                PositionedLayoutItem::InlineBox(inline_box) => {
                    let line_box = LineBox {
                        edge: inline_box.id as usize,
                        x: inline_box.x,
                        y: inline_box.y,
                        width: inline_box.width,
                    };
                    end = end.max(line_box.x + line_box.width);
                    counts |= self.box_counts(line_box.edge);
                    if let Some(aligned) = self.line_aligned(line_box.edge)
                        && aligned.height > tallest.height
                    {
                        tallest = aligned;
                    }
                    items.push(LineItem::Box(line_box));
                }
            }
        }
        let height = metrics.line_height.max(tallest.height);
        // The tallest box makes the line taller away from the edge it is
        // aligned to.
        let above = if tallest.to_bottom {
            height - metrics.line_height
        } else {
            0.0
        };
        self.align_to_line(&mut items[first..], metrics.block_min_coord - above, height);
        Frame {
            counts,
            top,
            height: if counts { height } else { 0.0 },
            delta: top - metrics.block_min_coord + above,
            content_end: end - metrics.hanging_advance,
            items: items.len() - first,
        }
    }

    /// Whether a glyph run makes its line count.
    fn run_counts(&self, run: &LineRun) -> bool {
        match self.span(run.span) {
            Some(Span::Text { .. }) => true,
            // Past the span limit, text sits in the span of its element.
            Some(_) => run.advance > 0.0,
            None => false,
        }
    }

    /// Whether the box `edge` makes its line count.
    fn box_counts(&self, edge: usize) -> bool {
        match self.edges.get(edge) {
            Some(Edge::Atomic { .. } | Edge::Tab(_)) => true,
            Some(&(Edge::Start(span) | Edge::End(span))) => {
                matches!(self.span(span), Some(Span::Element { spaced: true, .. }))
            }
            _ => false,
        }
    }

    /// Places the boxes among `items` that are aligned to the top or the
    /// bottom of their line, which starts at `top` and is `line_height` tall.
    fn align_to_line(&self, items: &mut [LineItem], top: f32, line_height: f32) {
        for item in items {
            if let LineItem::Box(line_box) = item
                && let Some(aligned) = self.line_aligned(line_box.edge)
            {
                let down = if aligned.to_bottom {
                    line_height - aligned.height
                } else {
                    0.0
                };
                line_box.y = top + down;
            }
        }
    }

    /// Breaks the lines on the worker that shaped the text, while its data is
    /// in the cache of the processor.
    ///
    /// `id` is the box of this root and `viewport` the width of the viewport.
    /// The width of the lines is a guess that holds for most paragraphs; if
    /// layout asks for another one, it breaks the lines again.
    pub(in crate::layout) fn prepare_lines(
        &mut self,
        ContentSource { styles, boxes, .. }: ContentSource<'_>,
        id: BoxId,
        viewport: f32,
    ) {
        let root = boxes.get(id);
        let align = style_of(styles, self.style_node).text_align;
        if !root.children.is_empty() || self.has_tabs() || align == TextAlign::Justify {
            return;
        }
        // Flex layout first asks an item for its intrinsic widths. Without
        // inline boxes, both follow from the same sizes.
        if self.edges.is_empty()
            && root
                .parent
                .is_some_and(|parent| boxes.get(parent).kind == BoxKind::Flex)
        {
            self.take_intrinsic_widths();
            return;
        }
        let Some(width) = auto_width(boxes, styles, id, viewport) else {
            return;
        };
        self.break_lines(Constraint::Width(width), width, align);
        self.broken = None;
        self.shaped.prepared = Some((width, align));
    }
}

fn alignment(align: TextAlign) -> Alignment {
    match align {
        TextAlign::Start | TextAlign::Left => Alignment::Start,
        TextAlign::End | TextAlign::Right => Alignment::End,
        TextAlign::Center => Alignment::Center,
        TextAlign::Justify => Alignment::Justify,
    }
}

/// The content width of the box `id` if it and the boxes around it are blocks
/// in flow with `width: auto`: `viewport` less the space around each box.
fn auto_width(boxes: &BoxTree, styles: &Styles, id: BoxId, viewport: f32) -> Option<f32> {
    let mut width = viewport;
    let mut current = Some(id);
    while let Some(id) = current {
        let layout_box = boxes.get(id);
        if !matches!(layout_box.kind, BoxKind::Block | BoxKind::InlineRoot)
            || layout_box.out_of_flow
        {
            return None;
        }
        let style = style_of(styles, layout_box.node);
        if !fills_container(style) {
            return None;
        }
        let around = paddings(style, None) + borders(style);
        width -= margin(&style.margin_left, None)
            + margin(&style.margin_right, None)
            + around.left
            + around.right;
        current = layout_box.parent;
    }
    Some(extent(width))
}

/// Whether a block of `style` is as wide as its container less margins,
/// borders and paddings in px. Percentages would need the width of the
/// container, and a minimum or maximum may give another width.
fn fills_container(style: &ComputedStyle) -> bool {
    let in_px = |value: &LengthPercentage| matches!(value, LengthPercentage::Length(_));
    let margin_in_px = |value: &LengthPercentageAuto| match value {
        LengthPercentageAuto::LengthPercentage(value) => in_px(value),
        LengthPercentageAuto::Auto => true,
    };
    style.width == LengthPercentageAuto::Auto
        && style.min_width == LengthPercentageAuto::Auto
        && style.max_width == LengthPercentageNone::None
        && margin_in_px(&style.margin_left)
        && margin_in_px(&style.margin_right)
        && in_px(&style.padding_left)
        && in_px(&style.padding_right)
}
