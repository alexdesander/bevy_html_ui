//! Placing: finds the box of every text and element on every line, and where
//! the atomic inlines and absolutely positioned boxes go.
//!
//! As in Chromium:
//!
//! - A text has a box on each line for its text, without the collapsible
//!   white space that hangs at the end of the line. Preserved white space
//!   that hangs has a box of its own, and so has a row of tabs. A preserved
//!   line break has an empty box.
//! - An element has a box on each line, as wide as its content and edges
//!   there, and as tall as the ascent and descent of its font with its padding
//!   and border.
//! - A culled element (see [`Span::Element`]) has a box only on lines where it
//!   has content. If it has none at all, it has an empty box where it starts.
//!
//! [`Placer`] goes over the lines. On each line it widens the extent of every
//! span by the items in it, and turns the extents into fragments at the end
//! of the line.

use parley::{BreakReason, Cluster, Line};

use super::{
    Edge, InlineLayout,
    lines::{Frame, LineBox, LineItem, LineRun},
    placed::{Fragment, PlacedBox, PlacedIn, Placement},
    spans::Span,
};
use crate::{
    css::values::WhiteSpace,
    layout::{
        Rect,
        style::{borders, margin, paddings, relative_offset},
    },
    style::Styles,
};

impl InlineLayout {
    /// Places the lines as they are broken in `container`.
    ///
    /// Percentages of paddings and margins refer to the width of the content
    /// box. Those of relatively positioned elements refer to it and to the
    /// height of the containing block.
    pub(in crate::layout) fn place(&self, styles: &Styles, container: PlacedIn) -> Placement {
        let mut placer = Placer::new(self, styles, container);
        let mut items = self.shaped.line_items.as_slice();
        let frames = &self.shaped.frames;
        for (index, (line, &frame)) in self.shaped.layout.lines().zip(frames).enumerate() {
            let (on_line, rest) = items.split_at(frame.items);
            items = rest;
            let current = CurrentLine::new(index, &line, frame);
            for &item in on_line {
                placer.item(&current, item);
            }
            placer.finish_line(&current);
            if let Some(span) = self.preserved_break(&line) {
                placer.preserved_break(&current, span);
            }
            placer.fragments.append(&mut placer.hanging);
        }
        placer.finish(container.height)
    }

    /// The span of the text whose preserved line break ends `line`, if one
    /// does.
    fn preserved_break(&self, line: &Line<'_, u32>) -> Option<u32> {
        if line.break_reason() != BreakReason::Explicit {
            return None;
        }
        let range = line.text_range();
        let text = self.shaped.text.get(range.clone())?;
        let (index, '\n' | '\r') = text.char_indices().next_back()? else {
            return None;
        };
        let cluster = Cluster::from_byte_index(&self.shaped.layout, range.start + index)?;
        let span = cluster.style().brush;
        matches!(self.span(span), Some(Span::Text { .. })).then_some(span)
    }
}

/// The ascent and descent of a font, in CSS px.
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) struct FontExtent {
    pub(super) ascent: f32,
    pub(super) descent: f32,
}

impl FontExtent {
    /// The vertical extent of text of this font on `baseline`.
    fn around(self, baseline: f32) -> Vertical {
        Vertical {
            top: baseline - self.ascent,
            bottom: baseline + self.descent,
        }
    }
}

/// A vertical extent, from the top of the content box.
#[derive(Clone, Copy)]
struct Vertical {
    top: f32,
    bottom: f32,
}

/// A horizontal extent, from the left of the content box.
#[derive(Clone, Copy)]
struct Horizontal {
    left: f32,
    right: f32,
}

impl Horizontal {
    /// The extent of an inline box.
    fn of_box(item: LineBox) -> Horizontal {
        Horizontal {
            left: item.x,
            right: item.x + item.width,
        }
    }
}

/// The line that is being placed.
#[derive(Clone, Copy)]
struct CurrentLine {
    index: usize,
    frame: Frame,
    /// Its baseline in parley's coordinates.
    baseline: f32,
    /// Where its content starts.
    start: f32,
}

impl CurrentLine {
    fn new(index: usize, line: &Line<'_, u32>, frame: Frame) -> CurrentLine {
        let metrics = line.metrics();
        CurrentLine {
            index,
            frame,
            baseline: metrics.baseline,
            start: metrics.offset + metrics.inline_min_coord,
        }
    }

    /// A y coordinate of parley's from the top of the content box. All of a
    /// line without height is at its top.
    fn y(&self, y: f32) -> f32 {
        if self.frame.counts {
            y + self.frame.delta
        } else {
            self.frame.top
        }
    }

    /// The extent of an element with `font` on `baseline`, `above` and
    /// `below` of which are its padding and border. It is empty on a line
    /// without height.
    fn element_extent(&self, font: FontExtent, baseline: f32, above: f32, below: f32) -> Vertical {
        if self.frame.counts {
            let text = font.around(baseline);
            Vertical {
                top: text.top - above,
                bottom: text.bottom + below,
            }
        } else {
            Vertical {
                top: self.frame.top,
                bottom: self.frame.top,
            }
        }
    }
}

/// What the placer knows of a span.
#[derive(Clone, Copy, Default)]
struct SpanState {
    /// The font of its first glyph run.
    font: Option<FontExtent>,
    /// Whether it has a box yet.
    placed: bool,
    /// Its horizontal extent on the current line, once something of it is
    /// there.
    extent: Option<Horizontal>,
    /// For a text, its vertical extent on the current line.
    text_extent: Option<Vertical>,
    /// For an element, how far its baseline is below that of its line.
    below_baseline: Option<f32>,
    /// For an element, the index of the line it was last on and its baseline
    /// there.
    baseline: Option<(usize, f32)>,
    /// For a culled element, where it starts and how tall it would be there.
    start: Option<(f32, Vertical)>,
}

/// The box of the last tab, which the next tab may continue.
struct TabRow {
    line: usize,
    span: u32,
    /// The index of its fragment.
    fragment: usize,
    /// Where the inline box of its last tab ends.
    end: f32,
}

impl TabRow {
    fn continues(&self, line: usize, span: u32, x: f32) -> bool {
        self.line == line && self.span == span && self.end == x
    }
}

/// A pass over the lines of an inline root that places what is on them.
struct Placer<'a> {
    inline: &'a InlineLayout,
    styles: &'a Styles,
    /// The width that percentages refer to.
    basis: f32,
    /// Where the content box is in the root's border box.
    offset: (f32, f32),
    root_font: FontExtent,
    /// By span.
    states: Vec<SpanState>,
    /// The spans with an extent on the current line.
    touched: Vec<u32>,
    fragments: Vec<Fragment>,
    /// The fragments that go after all others of the current line: white
    /// space that hangs, and line breaks.
    hanging: Vec<Fragment>,
    boxes: Vec<PlacedBox>,
    last_tab: Option<TabRow>,
    /// By span, the font of each text, for a tab before its first glyph.
    /// Empty if the content has no tabs.
    tab_fonts: Vec<Option<FontExtent>>,
}

impl<'a> Placer<'a> {
    fn new(inline: &'a InlineLayout, styles: &'a Styles, container: PlacedIn) -> Placer<'a> {
        let root_font = inline
            .shaped
            .layout
            .root_span_metrics()
            .map(|metrics| FontExtent {
                ascent: metrics.ascent,
                descent: metrics.descent,
            })
            .unwrap_or_default();
        Placer {
            inline,
            styles,
            basis: container.constraint.basis().unwrap_or(0.0),
            offset: container.offset,
            root_font,
            states: vec![SpanState::default(); inline.spans.len()],
            touched: Vec::new(),
            fragments: Vec::new(),
            hanging: Vec::new(),
            boxes: Vec::new(),
            last_tab: None,
            tab_fonts: tab_fonts(inline),
        }
    }

    /// Places `item`, which is on `line`.
    fn item(&mut self, line: &CurrentLine, item: LineItem) {
        match item {
            LineItem::Run(run) => self.run(line, run),
            LineItem::Box(item) => match self.inline.edges.get(item.edge) {
                Some(&Edge::Start(span)) => self.element_edge(line, item, span, true),
                Some(&Edge::End(span)) => self.element_edge(line, item, span, false),
                Some(&Edge::Tab(span)) => self.tab(line, item, span),
                Some(&Edge::Atomic { span, .. }) => self.atomic(line, item, span),
                Some(&Edge::Absolute { block, .. }) => self.absolute(line, item, block),
                None => {}
            },
        }
    }

    fn run(&mut self, line: &CurrentLine, run: LineRun) {
        let Some(kind) = self.inline.span(run.span) else {
            return;
        };
        self.states[run.span as usize].font.get_or_insert(run.font);
        match kind {
            Span::Text {
                parent,
                white_space,
            } => self.text_run(line, run, parent, white_space),
            Span::Element { .. } | Span::Br { .. } => self.element_run(line, run),
            Span::Root => {}
        }
    }

    /// Places a glyph run of a text whose element is that of span `parent`.
    fn text_run(&mut self, line: &CurrentLine, run: LineRun, parent: u32, white_space: WhiteSpace) {
        let content_end = line.frame.content_end;
        let (left, right) = (run.left, run.left + run.advance);
        let vertical = run.font.around(line.y(run.baseline));
        if right > content_end && white_space == WhiteSpace::PreWrap {
            let rect = self.rect(left.max(content_end), right, vertical);
            self.hanging.push(Fragment {
                run: run.span,
                rect,
            });
            self.states[run.span as usize].placed = true;
        }
        if left >= content_end && run.advance > 0.0 {
            return;
        }
        let extent = Horizontal {
            left,
            right: right.min(content_end),
        };
        self.extend(run.span, extent);
        self.states[run.span as usize].text_extent = Some(vertical);
        self.extend_with_ancestors(parent, extent);
    }

    /// Notes the baseline of an element or `<br>` from the glyph run of the
    /// mark in it. Past the span limit the run may hold text of the element.
    fn element_run(&mut self, line: &CurrentLine, run: LineRun) {
        self.note_baseline(line, run.span, run.baseline);
        if run.advance > 0.0 {
            let extent = Horizontal {
                left: run.left,
                right: (run.left + run.advance).min(line.frame.content_end),
            };
            self.extend_with_ancestors(run.span, extent);
        }
    }

    /// Notes `baseline`, in parley's coordinates, as that of the element of
    /// `span` on `line`. Returns it from the top of the content box.
    fn note_baseline(&mut self, line: &CurrentLine, span: u32, baseline: f32) -> f32 {
        let state = &mut self.states[span as usize];
        state.below_baseline.get_or_insert(baseline - line.baseline);
        let baseline = line.y(baseline);
        state.baseline = Some((line.index, baseline));
        baseline
    }

    /// Places the box at the start (`starts`) or the end of the element of
    /// `span`. The box has no height and sits on the element's baseline.
    fn element_edge(&mut self, line: &CurrentLine, item: LineBox, span: u32, starts: bool) {
        let baseline = self.note_baseline(line, span, item.y);
        let kind = self.inline.span(span);
        if kind.is_some_and(Span::is_culled) {
            let state = &mut self.states[span as usize];
            if state.start.is_none() {
                let font = state.font.unwrap_or(self.root_font);
                state.start = Some((item.x, line.element_extent(font, baseline, 0.0, 0.0)));
            }
            return;
        }
        // The element's box leaves out its margin, but the elements around
        // it hold that too.
        let style = self.inline.span_style(span, self.styles);
        let (first, last) = self.inline.span_sides(span);
        let outer = Horizontal::of_box(item);
        let mut own = outer;
        if starts && first {
            own.left = item.x + margin(&style.margin_left, Some(self.basis));
        } else if !starts && last {
            own.right = item.x + item.width - margin(&style.margin_right, Some(self.basis));
        }
        self.extend(span, own);
        if let Some(parent) = kind.and_then(Span::parent) {
            self.extend_with_ancestors(parent, outer);
        }
    }

    /// Places a tab in the text of `span`. The text before a tab, the tabs in
    /// a row and the text after them have a box each. A tab that hangs has
    /// its whole width.
    fn tab(&mut self, line: &CurrentLine, item: LineBox, span: u32) {
        let Some(Span::Text { parent, .. }) = self.inline.span(span) else {
            return;
        };
        let text_before = self.finish_text_before_tab(span);
        let right = item.x + self.inline.tab_width(item.x - line.start);
        let row = self
            .last_tab
            .as_mut()
            .filter(|row| !text_before && row.continues(line.index, span, item.x));
        if let Some(row) = row {
            row.end = item.x + item.width;
            let rect = &mut self.fragments[row.fragment].rect;
            rect.width = self.offset.0 + right - rect.x;
        } else {
            let font = self.states[span as usize]
                .font
                .or_else(|| self.tab_fonts.get(span as usize).copied().flatten())
                .unwrap_or(self.root_font);
            self.last_tab = Some(TabRow {
                line: line.index,
                span,
                fragment: self.fragments.len(),
                end: item.x + item.width,
            });
            let rect = self.rect(item.x, right, font.around(line.y(item.y)));
            self.fragments.push(Fragment { run: span, rect });
        }
        self.states[span as usize].placed = true;
        self.extend_with_ancestors(parent, Horizontal::of_box(item));
    }

    /// Gives the text of `span` on the current line up to here a box of its
    /// own. Returns whether there is any.
    fn finish_text_before_tab(&mut self, span: u32) -> bool {
        let state = &mut self.states[span as usize];
        let extent = state.extent.take();
        if let Some(Horizontal { left, right }) = extent
            && let Some(vertical) = state.text_extent
        {
            let rect = self.rect(left, right, vertical);
            self.fragments.push(Fragment { run: span, rect });
        }
        extent.is_some()
    }

    /// Places an atomic inline in the element of `span`.
    fn atomic(&mut self, line: &CurrentLine, item: LineBox, span: u32) {
        self.boxes.push(PlacedBox {
            edge: item.edge,
            x: item.x,
            y: line.y(item.y),
        });
        self.extend_with_ancestors(span, Horizontal::of_box(item));
    }

    /// Finds the static position of an absolutely positioned element: where
    /// it would sit on the line, or for one that is block-level (`block`) the
    /// start of the next line if something comes before it on this one.
    fn absolute(&mut self, line: &CurrentLine, item: LineBox, block: bool) {
        let frame = line.frame;
        let (x, y) = if block && item.x > line.start {
            (0.0, frame.top + frame.height)
        } else if block {
            (0.0, frame.top)
        } else {
            (item.x, frame.top)
        };
        self.boxes.push(PlacedBox {
            edge: item.edge,
            x,
            y,
        });
    }

    /// Turns the extents on `line` into fragments, in the order of the spans.
    fn finish_line(&mut self, line: &CurrentLine) {
        self.touched.sort_unstable();
        for index in 0..self.touched.len() {
            let span = self.touched[index];
            let state = &mut self.states[span as usize];
            let extent = state.extent.take();
            let text_extent = state.text_extent.take();
            let vertical = match self.inline.spans[span as usize] {
                Span::Root => None,
                Span::Text { .. } => text_extent,
                Span::Element { .. } | Span::Br { .. } => Some(self.element_extent(line, span)),
            };
            if let Some(Horizontal { left, right }) = extent
                && let Some(vertical) = vertical
            {
                let rect = self.rect(left, right, vertical);
                self.states[span as usize].placed = true;
                self.fragments.push(Fragment { run: span, rect });
            }
        }
        self.touched.clear();
    }

    /// The vertical extent of the element of `span` on `line`.
    fn element_extent(&self, line: &CurrentLine, span: u32) -> Vertical {
        let state = &self.states[span as usize];
        let baseline = match state.baseline {
            Some((index, baseline)) if index == line.index => baseline,
            // It goes on from an earlier line, with no edge or mark on this
            // one.
            _ => line.y(line.baseline + state.below_baseline.unwrap_or(0.0)),
        };
        let font = state.font.unwrap_or(self.root_font);
        let style = self.inline.span_style(span, self.styles);
        let around = paddings(style, Some(self.basis)) + borders(style);
        line.element_extent(font, baseline, around.top, around.bottom)
    }

    /// Gives the preserved line break of the text of `span` an empty box where
    /// `line` ends.
    fn preserved_break(&mut self, line: &CurrentLine, span: u32) {
        let font = self.states[span as usize].font.unwrap_or(self.root_font);
        let vertical = font.around(line.y(line.baseline));
        let end = line.frame.content_end;
        let rect = self.rect(end, end, vertical);
        self.hanging.push(Fragment { run: span, rect });
        self.states[span as usize].placed = true;
    }

    /// Gives each culled element without a box an empty one where it starts,
    /// and moves everything with the relatively positioned elements around
    /// it. `height` is that of the containing block.
    fn finish(mut self, height: Option<f32>) -> Placement {
        for (span, state) in self.states.iter().enumerate() {
            if let Some((x, vertical)) = state.start
                && !state.placed
            {
                let rect = self.rect(x, x, vertical);
                self.fragments.push(Fragment {
                    run: span as u32,
                    rect,
                });
            }
        }
        let shifts = self.shifts(height);
        if !shifts.is_empty() {
            self.shift(&shifts);
        }
        Placement {
            fragments: self.fragments,
            boxes: self.boxes,
            shifts,
        }
    }

    /// How far each span moves with the relatively positioned elements around
    /// it. Empty without such an element.
    fn shifts(&self, height: Option<f32>) -> Vec<(f32, f32)> {
        let spans = &self.inline.spans;
        if !spans.iter().any(|span| span.is_relative()) {
            return Vec::new();
        }
        let mut shifts = vec![(0.0, 0.0); spans.len()];
        for (index, span) in spans.iter().enumerate() {
            let (x, y) = if span.is_relative() {
                let style = self.inline.span_style(index as u32, self.styles);
                relative_offset(style, self.basis, height)
            } else {
                (0.0, 0.0)
            };
            // A parent has a smaller index, so its shift is known.
            let parent = span.parent().and_then(|parent| shifts.get(parent as usize));
            let (parent_x, parent_y) = parent.copied().unwrap_or_default();
            shifts[index] = (x + parent_x, y + parent_y);
        }
        shifts
    }

    /// Moves each fragment and box with its span.
    fn shift(&mut self, shifts: &[(f32, f32)]) {
        for fragment in &mut self.fragments {
            let (x, y) = shifts[fragment.run as usize];
            fragment.rect.x += x;
            fragment.rect.y += y;
        }
        for placed in &mut self.boxes {
            if let Some(&(Edge::Atomic { span, .. } | Edge::Absolute { span, .. })) =
                self.inline.edges.get(placed.edge)
            {
                let (x, y) = shifts.get(span as usize).copied().unwrap_or_default();
                placed.x += x;
                placed.y += y;
            }
        }
    }

    /// Widens the extent of `span` on the current line to hold `with`.
    fn extend(&mut self, span: u32, with: Horizontal) {
        let Some(state) = self.states.get_mut(span as usize) else {
            return;
        };
        match &mut state.extent {
            Some(extent) => {
                extent.left = extent.left.min(with.left);
                extent.right = extent.right.max(with.right);
            }
            extent => {
                *extent = Some(with);
                self.touched.push(span);
            }
        }
    }

    /// Widens the extents of `span` and of the elements around it, but not
    /// that of the root.
    fn extend_with_ancestors(&mut self, mut span: u32, with: Horizontal) {
        while span != 0 {
            self.extend(span, with);
            // A parent has a smaller index, so this ends.
            match self.inline.span(span).and_then(Span::parent) {
                Some(parent) if parent < span => span = parent,
                _ => break,
            }
        }
    }

    /// A rectangle in the root's border box.
    fn rect(&self, left: f32, right: f32, Vertical { top, bottom }: Vertical) -> Rect {
        Rect {
            x: self.offset.0 + left,
            y: self.offset.1 + top,
            width: right - left,
            height: bottom - top,
        }
    }
}

/// By span, the font of the first glyph run of each. Empty if the content has
/// no tabs, as only those need it.
fn tab_fonts(inline: &InlineLayout) -> Vec<Option<FontExtent>> {
    if !inline.edges.iter().any(|edge| matches!(edge, Edge::Tab(_))) {
        return Vec::new();
    }
    let mut fonts = vec![None; inline.spans.len()];
    for item in &inline.shaped.line_items {
        if let LineItem::Run(run) = item
            && let Some(slot) = fonts.get_mut(run.span as usize)
        {
            slot.get_or_insert(run.font);
        }
    }
    fonts
}
