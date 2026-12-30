//! How the walk hands content to parley: style spans, text, and the inline
//! boxes at element edges.

use parley::{
    InlineBox, InlineBoxKind, LineHeight, OverflowWrap, StyleProperty, TreeBuilder, VerticalAlign,
};

use crate::{
    layout::text::{TextFonts, text_style},
    style::ComputedStyle,
};

/// The parley builder of a walk.
///
/// A walk that only lists the content again has no builder: every method then
/// does nothing.
///
/// An inline box is named by the index of its edge in the inline layout. It
/// starts without a size, which layout sets later.
pub(super) struct TextBuilder<'a, 'p> {
    parley: Option<(&'a mut TreeBuilder<'p, u32>, TextFonts<'a>)>,
    /// Whether a word too long for its line may break anywhere.
    break_words: bool,
}

impl<'a, 'p> TextBuilder<'a, 'p> {
    /// The builder of a walk that shapes nothing.
    pub(super) fn none() -> Self {
        TextBuilder {
            parley: None,
            break_words: false,
        }
    }

    pub(super) fn new(
        parley: &'a mut TreeBuilder<'p, u32>,
        fonts: TextFonts<'a>,
        break_words: bool,
    ) -> Self {
        TextBuilder {
            parley: Some((parley, fonts)),
            break_words,
        }
    }

    /// Opens the span `span` of an inline element.
    pub(super) fn open_element(&mut self, style: &ComputedStyle, span: u32) {
        if let Some((parley, fonts)) = &mut self.parley {
            let mut text = text_style(style, span, *fonts);
            if self.break_words {
                text.overflow_wrap = OverflowWrap::BreakWord;
            }
            parley.push_style_span(text);
        }
    }

    /// Opens the span `span` of a `<br>`.
    pub(super) fn open_line_break(&mut self, style: &ComputedStyle, span: u32) {
        if let Some((parley, fonts)) = &mut self.parley {
            parley.push_style_span(text_style(style, span, *fonts));
        }
    }

    /// Opens the span `span` of a text in the style of the element around it.
    pub(super) fn open_text(&mut self, span: u32) {
        if let Some((parley, _)) = &mut self.parley {
            parley.push_style_modification_span(&[
                StyleProperty::Brush(span),
                // It applies to the element, not again to its text.
                StyleProperty::VerticalAlign(VerticalAlign::BASELINE),
            ]);
        }
    }

    /// Closes the span opened last.
    pub(super) fn close(&mut self) {
        if let Some((parley, _)) = &mut self.parley {
            parley.pop_style_span();
        }
    }

    pub(super) fn text(&mut self, text: &str) {
        if let Some((parley, _)) = &mut self.parley
            && !text.is_empty()
        {
            parley.push_text(text);
        }
    }

    pub(super) fn char(&mut self, char: char) {
        self.text(char.encode_utf8(&mut [0; 4]));
    }

    /// Adds the edge box `edge` after `mark`, which tells
    /// [`line_break`](crate::layout::text::line_break) what the box is.
    pub(super) fn edge_box(&mut self, mark: char, edge: usize) {
        self.char(mark);
        self.in_flow_box(edge, VerticalAlign::BASELINE);
    }

    /// Adds the in-flow box `edge`.
    ///
    /// parley spaces the U+FFFC of a box as a letter. Chromium does not do so
    /// for an atomic inline or the edge of an element, so the box sits in a
    /// span without letter and word spacing.
    pub(super) fn in_flow_box(&mut self, edge: usize, align: VerticalAlign) {
        if let Some((parley, _)) = &mut self.parley {
            parley.push_style_modification_span(&[
                StyleProperty::LetterSpacing(0.0),
                StyleProperty::WordSpacing(0.0),
                StyleProperty::VerticalAlign(VerticalAlign::BASELINE),
            ]);
            parley.push_inline_box(empty_box(edge, InlineBoxKind::InFlow, align));
            parley.pop_style_span();
        }
    }

    /// Adds the box `edge` of an absolutely positioned element.
    pub(super) fn out_of_flow_box(&mut self, edge: usize) {
        if let Some((parley, _)) = &mut self.parley {
            parley.push_inline_box(empty_box(
                edge,
                InlineBoxKind::OutOfFlow,
                VerticalAlign::BASELINE,
            ));
        }
    }

    /// Adds a copy of `char`, the character on the far side of an edge box,
    /// without a size.
    ///
    /// The line breaking rules of the text then find the break opportunity
    /// between the characters around the box.
    pub(super) fn copy(&mut self, char: char) {
        self.open_unsized();
        self.char(char);
        self.close();
    }

    /// Adds a tab without a size, and after it the box `edge`, which takes the
    /// width of the tab. This keeps letter spacing off the tab.
    pub(super) fn tab(&mut self, edge: usize) {
        self.open_unsized();
        self.char('\t');
        if let Some((parley, _)) = &mut self.parley {
            parley.push_inline_box(empty_box(
                edge,
                InlineBoxKind::InFlow,
                VerticalAlign::BASELINE,
            ));
        }
        self.close();
    }

    /// Opens a part of the root's span at font size 0, without line height
    /// and spacing.
    fn open_unsized(&mut self) {
        if let Some((parley, _)) = &mut self.parley {
            parley.push_style_modification_span(&[
                StyleProperty::Brush(0),
                StyleProperty::FontSize(0.0),
                StyleProperty::LineHeight(LineHeight::Absolute(0.0)),
                StyleProperty::LetterSpacing(0.0),
                StyleProperty::WordSpacing(0.0),
                StyleProperty::VerticalAlign(VerticalAlign::BASELINE),
            ]);
        }
    }
}

/// An inline box without a size.
fn empty_box(edge: usize, kind: InlineBoxKind, vertical_align: VerticalAlign) -> InlineBox {
    InlineBox {
        id: edge as u64,
        kind,
        index: 0,
        width: 0.0,
        height: 0.0,
        baseline: None,
        vertical_align,
    }
}
