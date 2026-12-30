//! The walk: lists the content of an inline root as runs, spans and edges,
//! and hands its text to parley.
//!
//! The walk runs once with a builder when the text is shaped. Later changes
//! that leave the shaped text as it is, such as a new color, walk again
//! without one.

use super::{
    ContentSource, InlineLayout,
    decorations::{Decoration, block_decorations, push_decorations},
    shape::{field_kind, field_line},
    spans::{Edge, InlineItem, Span, has_end, is_spaced},
    text_builder::TextBuilder,
    white_space::{Ahead, collapsible, look_ahead, shown},
};
use crate::{
    Owner,
    css::values::{Position, WhiteSpace},
    layout::{
        BoxId,
        style::style_of,
        text::{END_MARK, OBJECT, START_MARK, vertical_align},
    },
    limits::MAX_INLINE_SPANS,
    style::ComputedStyle,
};

/// What a `<br>` is in the text: a forced break that no white space
/// processing collapses.
pub(super) const LINE_SEPARATOR: char = '\u{2028}';

/// A break opportunity that takes no space.
const ZERO_WIDTH_SPACE: char = '\u{200B}';

impl InlineLayout {
    /// Lists the runs, spans, edges and layers of the content, and adds it to
    /// `builder`.
    pub(super) fn walk(&mut self, source: ContentSource<'_>, builder: TextBuilder<'_, '_>) {
        let ContentSource { dom, styles, .. } = source;
        self.runs.clear();
        self.spans.clear();
        self.edges.clear();
        self.layers.of_span.clear();
        self.crowded = false;
        let style = style_of(styles, self.style_node);
        self.field = field_kind(style);
        let root = &*field_line(style);
        let decorations = block_decorations(dom, styles, self.style_node);
        self.push_span(Span::Root, self.style_node, root, decorations.clone(), 0);
        // A single text has no neighbors whose white space matters.
        if let [InlineItem::Text(node)] = *self.items.as_slice()
            && let Some(text) = node.text(dom, styles)
            && !text.contains('\t')
        {
            self.list_single_text(node, text, root, decorations, builder);
            return;
        }
        let ahead = look_ahead(&self.items, root, source);
        Walk {
            inline: self,
            source,
            builder,
            ahead,
            root: OpenElement {
                span: Some(0),
                content_span: 0,
                style: root,
                decorations,
                layer: 0,
            },
            open: Vec::new(),
            after_space: true,
            last_char: None,
            tabs: 0,
        }
        .run();
        self.layers.list(&self.spans, &self.edges);
    }

    /// Lists the content of a root that holds only the text `text` of `node`.
    fn list_single_text(
        &mut self,
        node: Owner,
        text: &str,
        root: &ComputedStyle,
        decorations: Vec<Decoration>,
        mut builder: TextBuilder<'_, '_>,
    ) {
        let text = text.trim_matches(|char| collapsible(char, root.white_space));
        self.layers.list_single_text(!text.is_empty());
        if text.is_empty() {
            return;
        }
        let kind = Span::Text {
            parent: 0,
            white_space: root.white_space,
        };
        let span = self.push_span(kind, node, root, decorations, 0);
        builder.open_text(span);
        builder.text(text);
        builder.close();
    }
}

/// An element whose end the walk has not reached.
struct OpenElement<'s> {
    /// The span of the element. `None` past the span limit.
    span: Option<u32>,
    /// The span its content goes in: its own, or without one the nearest
    /// around it.
    content_span: u32,
    /// The style its content takes.
    style: &'s ComputedStyle,
    /// The decorations of the text in it.
    decorations: Vec<Decoration>,
    /// The layer its content paints in.
    layer: u32,
}

/// The state of a walk over the items of an inline root.
struct Walk<'w, 'p> {
    inline: &'w mut InlineLayout,
    source: ContentSource<'w>,
    builder: TextBuilder<'w, 'p>,
    /// What comes after each item.
    ahead: Vec<Ahead>,
    root: OpenElement<'w>,
    /// The open inline elements, outermost first.
    open: Vec<OpenElement<'w>>,
    /// Whether the content so far ends in collapsible white space or a forced
    /// break, or there is none. Collapsible white space that follows goes.
    after_space: bool,
    /// The last character of the content so far, as shown. `None` at the
    /// start of a line.
    last_char: Option<char>,
    /// How many tabs have a box. Each takes a style in parley as a span does,
    /// so it counts toward the span limit.
    tabs: usize,
}

impl Walk<'_, '_> {
    fn run(mut self) {
        // By index: the items would otherwise stay borrowed from the layout
        // that the steps write to.
        for index in 0..self.inline.items.len() {
            match self.inline.items[index] {
                InlineItem::Open { node, first } => self.open_element(index, node, first),
                InlineItem::Close { last, .. } => self.close_element(index, last),
                InlineItem::Text(node) => self.text(index, node),
                InlineItem::Br(node) => self.line_break(node),
                InlineItem::Atomic(id) => self.atomic(id),
                InlineItem::Absolute(id) => self.absolute(id),
            }
        }
    }

    /// The innermost open element, or the root.
    fn parent(&self) -> &OpenElement<'_> {
        self.open.last().unwrap_or(&self.root)
    }

    /// Whether the span limit is reached.
    fn is_full(&self) -> bool {
        self.inline.spans.len() + self.tabs >= MAX_INLINE_SPANS
    }

    fn next_edge(&self) -> usize {
        self.inline.edges.len()
    }

    fn open_element(&mut self, index: usize, node: Owner, first: bool) {
        let full = self.is_full();
        let parent = self.open.last().unwrap_or(&self.root);
        let (parent_span, parent_layer) = (parent.content_span, parent.layer);
        let mut decorations = parent.decorations.clone();
        if full {
            let element = OpenElement {
                span: None,
                content_span: parent_span,
                style: parent.style,
                decorations,
                layer: parent_layer,
            };
            self.inline.crowded = true;
            self.open.push(element);
            return;
        }
        let style = self.source.styles.of(node).unwrap_or(parent.style);
        push_decorations(&mut decorations, style);
        let relative = style.position == Position::Relative;
        let layered = relative || style.rare.opacity < 1.0;
        let spaced = is_spaced(style);
        let kind = Span::Element {
            parent: parent_span,
            first,
            last: false,
            spaced,
            culled: !spaced && !relative && !style.is_decorated(),
            relative,
            layered,
        };
        let layer = if layered {
            self.inline.spans.len() as u32
        } else {
            parent_layer
        };
        let span = self
            .inline
            .push_span(kind, node, style, decorations.clone(), layer);
        self.copy_next_char(index);
        self.builder.open_element(style, span);
        self.builder.edge_box(START_MARK, self.next_edge());
        self.inline.edges.push(Edge::Start(span));
        self.open.push(OpenElement {
            span: Some(span),
            content_span: span,
            style,
            decorations,
            layer,
        });
    }

    /// Before the box that starts an element, repeats the character that
    /// follows it, so that the line may break there.
    ///
    /// Nothing is needed after a space, where the mark before the box lets
    /// the line break.
    fn copy_next_char(&mut self, index: usize) {
        if let (Some(before), Some(after)) = (self.last_char, self.ahead[index].first)
            && !before.is_whitespace()
            && !after.is_whitespace()
        {
            self.builder.copy(after);
        }
    }

    fn close_element(&mut self, index: usize, last: bool) {
        let Some(element) = self.open.pop() else {
            return;
        };
        let Some(span) = element.span else {
            return;
        };
        if let Some(Span::Element { last: is_last, .. }) = self.inline.spans.get_mut(span as usize)
        {
            *is_last = last;
        }
        let has_end = last && has_end(element.style);
        if has_end {
            self.builder.edge_box(END_MARK, self.next_edge());
        }
        self.builder.close();
        if has_end {
            self.copy_last_char(index);
            self.inline.edges.push(Edge::End(span));
        }
    }

    /// After the box that ends an element, repeats the character before it,
    /// so that the line may break there.
    fn copy_last_char(&mut self, index: usize) {
        let ahead = self.ahead[index];
        // After collapsible white space, more of it goes.
        let after = if self.after_space {
            ahead.content
        } else {
            ahead.first
        };
        if let (Some(before), Some(after)) = (self.last_char, after)
            && (before == ' ' || !before.is_whitespace())
            && !after.is_whitespace()
        {
            // A second space would collapse, stretch in justified text, or
            // hang at the end of the line.
            let copy = if before == ' ' {
                ZERO_WIDTH_SPACE
            } else {
                before
            };
            self.builder.copy(copy);
        }
    }

    fn text(&mut self, index: usize, node: Owner) {
        let ContentSource { dom, styles, .. } = self.source;
        let white_space = self.parent().style.white_space;
        let text = node.text(dom, styles).unwrap_or("");
        let Some(text) = self.trim(text, index, white_space) else {
            return;
        };
        if self.is_full() {
            self.inline.crowded = true;
            self.builder.text(text);
            return;
        }
        let parent = self.open.last().unwrap_or(&self.root);
        let kind = Span::Text {
            parent: parent.content_span,
            white_space,
        };
        let span = self.inline.push_span(
            kind,
            node,
            parent.style,
            parent.decorations.clone(),
            parent.layer,
        );
        self.builder.open_text(span);
        if collapsible('\t', white_space) {
            self.builder.text(text);
        } else {
            self.text_with_tabs(text, span);
        }
        self.builder.close();
    }

    /// Cuts off the collapsible white space at the ends of the text at
    /// `index` that its neighbors make go, and notes how the rest ends.
    /// Returns `None` if nothing is left.
    fn trim<'t>(
        &mut self,
        text: &'t str,
        index: usize,
        white_space: WhiteSpace,
    ) -> Option<&'t str> {
        let goes = |char| collapsible(char, white_space);
        let mut text = text;
        if self.after_space {
            text = text.trim_start_matches(goes);
        }
        if self.ahead[index].line_ends {
            text = text.trim_end_matches(goes);
        }
        let last = text.chars().next_back()?;
        self.after_space = goes(last) || (white_space == WhiteSpace::PreLine && last == '\n');
        self.last_char = Some(shown(last, white_space));
        Some(text)
    }

    /// Adds a text whose tabs are preserved. Each tab gets a box, whose width
    /// is set when the lines are broken.
    fn text_with_tabs(&mut self, text: &str, span: u32) {
        let mut rest = text;
        while !self.is_full()
            && let Some((before, after)) = rest.split_once('\t')
        {
            self.builder.text(before);
            self.builder.tab(self.next_edge());
            self.inline.edges.push(Edge::Tab(span));
            self.tabs += 1;
            rest = after;
        }
        if rest.contains('\t') {
            self.inline.crowded = true;
        }
        self.builder.text(rest);
    }

    fn line_break(&mut self, node: Owner) {
        self.after_space = true;
        self.last_char = None;
        if self.is_full() {
            self.inline.crowded = true;
            self.builder.char(LINE_SEPARATOR);
            return;
        }
        let parent = self.open.last().unwrap_or(&self.root);
        let style = self.source.styles.of(node).unwrap_or(parent.style);
        let kind = Span::Br {
            parent: parent.content_span,
        };
        let decorations = parent.decorations.clone();
        let span = self
            .inline
            .push_span(kind, node, style, decorations, parent.layer);
        self.builder.open_line_break(style, span);
        self.builder.edge_box(START_MARK, self.next_edge());
        self.builder.char(LINE_SEPARATOR);
        self.builder.close();
        self.inline.edges.push(Edge::Start(span));
    }

    fn atomic(&mut self, id: BoxId) {
        self.after_space = false;
        self.last_char = Some(OBJECT);
        let ContentSource { styles, boxes, .. } = self.source;
        let style = style_of(styles, boxes.get(id).node);
        let align = vertical_align(style.vertical_align);
        self.builder.in_flow_box(self.next_edge(), align);
        let span = self.parent().content_span;
        self.inline.edges.push(Edge::Atomic { id, span, align });
    }

    fn absolute(&mut self, id: BoxId) {
        let ContentSource { styles, boxes, .. } = self.source;
        let node = boxes.get(id).node;
        let block = node
            .and_then(|node| styles.of(node))
            .is_some_and(|style| !style.was_inline);
        self.builder.out_of_flow_box(self.next_edge());
        let span = self.parent().content_span;
        self.inline.edges.push(Edge::Absolute { id, span, block });
    }
}
