//! The pieces of an inline root: its content items, the style spans made of
//! them, and the inline boxes at their edges.

use parley::VerticalAlign;

use super::{InlineLayout, decorations::Decoration};
use crate::{
    Owner,
    css::values::{Color, Length, LengthPercentage, LengthPercentageAuto, Visibility, WhiteSpace},
    layout::BoxId,
    style::ComputedStyle,
};

/// A piece of the content of an inline root.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum InlineItem {
    /// The start of an inline element.
    Open {
        node: Owner,
        /// Whether the element starts here. It is false for a part of the
        /// element that follows a block inside it.
        first: bool,
    },
    /// The end of an inline element.
    Close {
        node: Owner,
        /// Whether the element ends here. It is false for a part of the
        /// element that a block inside it follows.
        last: bool,
    },
    Text(Owner),
    /// A `<br>`: a forced line break.
    Br(Owner),
    /// An atomic inline: laid out as a box of its own and placed on a line.
    Atomic(BoxId),
    /// An absolutely positioned element. Its static position is where it
    /// would sit on its line.
    Absolute(BoxId),
}

/// How a span paints.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct InlineRun {
    /// The element or text node of the span. For the root's span, the block
    /// container.
    pub(crate) node: Owner,
    pub(crate) color: Color,
    /// The lines drawn through the text, those of the outermost element
    /// first, each in the color of the element that draws it.
    ///
    /// They come from the block container, from the inline elements around the
    /// text, and from the ancestors whose decorations reach them (CSS Text
    /// Decoration 3 section 2: not into atomic inlines or out-of-flow boxes).
    pub(crate) decorations: Vec<Decoration>,
    /// Whether `visibility` is `visible`. For a text, that of its element.
    pub(crate) visible: bool,
}

/// What a span is.
///
/// `parent` is the span around it, which always has a smaller index.
#[derive(Clone, Copy, Debug)]
pub(super) enum Span {
    Root,
    /// An inline element.
    Element {
        parent: u32,
        /// Whether its start margin, border and padding are in this root.
        first: bool,
        /// Whether its end margin, border and padding are in this root.
        last: bool,
        /// Whether it has any margin, border or padding. A line with such an
        /// element takes height even without text.
        spaced: bool,
        /// Whether it gets no box on a line where it has no content, as in
        /// Chromium: it is not spaced, has no background, shadow or border
        /// image, and is not relatively positioned.
        culled: bool,
        /// Whether it is relatively positioned.
        relative: bool,
        /// Whether it paints in a layer of its own: it is relatively
        /// positioned or translucent.
        layered: bool,
    },
    Text {
        parent: u32,
        white_space: WhiteSpace,
    },
    Br {
        parent: u32,
    },
}

impl Span {
    pub(super) fn parent(self) -> Option<u32> {
        match self {
            Span::Root => None,
            Span::Element { parent, .. } | Span::Text { parent, .. } | Span::Br { parent } => {
                Some(parent)
            }
        }
    }

    pub(super) fn is_culled(self) -> bool {
        matches!(self, Span::Element { culled: true, .. })
    }

    pub(super) fn is_relative(self) -> bool {
        matches!(self, Span::Element { relative: true, .. })
    }
}

/// What an inline box of the parley layout stands for.
#[derive(Clone, Copy, Debug)]
pub(in crate::layout) enum Edge {
    /// The start edge of the element of a span.
    Start(u32),
    /// The end edge of the element of a span.
    End(u32),
    /// An atomic inline.
    Atomic {
        id: BoxId,
        /// The span it is in.
        span: u32,
        align: VerticalAlign,
    },
    /// An absolutely positioned element.
    Absolute {
        id: BoxId,
        /// The span it is in.
        span: u32,
        /// Whether it was block-level before absolute positioning made it
        /// so. Its static position is then below its line, unless nothing
        /// comes before it on the line.
        block: bool,
    },
    /// A preserved tab in the text of a span. It is as wide as the way to the
    /// next tab stop on its line.
    Tab(u32),
}

/// The size of an inline box, in CSS px. For an atomic inline this is its
/// margin box.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(in crate::layout) struct EdgeSize {
    pub(in crate::layout) width: f32,
    pub(in crate::layout) height: f32,
    /// The distance of the baseline from the top. `None` puts the bottom of
    /// the box on the baseline of the line.
    pub(in crate::layout) baseline: Option<f32>,
}

impl EdgeSize {
    /// The size of an edge box: it is `width` wide and has no height.
    pub(in crate::layout) fn of_width(width: f32) -> EdgeSize {
        EdgeSize {
            width,
            ..EdgeSize::default()
        }
    }
}

impl InlineLayout {
    /// Appends a span of `node`, whose element has the style `style`, and
    /// returns the span.
    pub(super) fn push_span(
        &mut self,
        kind: Span,
        node: Owner,
        style: &ComputedStyle,
        decorations: Vec<Decoration>,
        layer: u32,
    ) -> u32 {
        let span = self.spans.len() as u32;
        self.runs.push(InlineRun {
            node,
            color: style.color,
            decorations,
            visible: style.visibility == Visibility::Visible,
        });
        self.spans.push(kind);
        self.layers.of_span.push(layer);
        span
    }

    pub(super) fn span(&self, span: u32) -> Option<Span> {
        self.spans.get(span as usize).copied()
    }

    /// How the span `span` paints.
    pub(crate) fn run(&self, span: u32) -> Option<&InlineRun> {
        self.runs.get(span as usize)
    }

    /// The element or text node of the span `span`.
    pub(crate) fn span_node(&self, span: u32) -> Option<Owner> {
        self.run(span).map(|run| run.node)
    }

    /// Whether the start and the end margin, border and padding of the
    /// element of `span` are in this root.
    pub(crate) fn span_sides(&self, span: u32) -> (bool, bool) {
        match self.span(span) {
            Some(Span::Element { first, last, .. }) => (first, last),
            _ => (false, false),
        }
    }

    /// The span of the nearest relatively positioned element around the
    /// content of `span`, which may be `span` itself. It is the containing
    /// block of the absolutely positioned boxes there.
    pub(in crate::layout) fn positioned(&self, mut span: u32) -> Option<u32> {
        loop {
            let kind = self.span(span)?;
            if kind.is_relative() {
                return Some(span);
            }
            // A parent has a smaller index, so this ends.
            span = kind.parent().filter(|&parent| parent < span)?;
        }
    }
}

/// Whether an element has a margin, border or padding at its end.
pub(super) fn has_end(style: &ComputedStyle) -> bool {
    !no_margin(&style.margin_right)
        || style.border_right_width != 0.0
        || !is_zero(&style.padding_right)
}

/// Whether an element has any margin, border or padding.
pub(super) fn is_spaced(style: &ComputedStyle) -> bool {
    has_end(style)
        || !no_margin(&style.margin_left)
        || !no_margin(&style.margin_top)
        || !no_margin(&style.margin_bottom)
        || [
            style.border_left_width,
            style.border_top_width,
            style.border_bottom_width,
        ]
        .iter()
        .any(|&width| width != 0.0)
        || !is_zero(&style.padding_left)
        || !is_zero(&style.padding_top)
        || !is_zero(&style.padding_bottom)
}

/// Whether a margin is `auto` or 0.
fn no_margin(value: &LengthPercentageAuto) -> bool {
    match value {
        LengthPercentageAuto::Auto => true,
        LengthPercentageAuto::LengthPercentage(value) => is_zero(value),
    }
}

fn is_zero(value: &LengthPercentage) -> bool {
    matches!(value, LengthPercentage::Length(Length::Px(px)) if *px == 0.0)
}
