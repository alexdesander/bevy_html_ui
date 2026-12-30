//! Shaping: turns the content of an inline root into glyphs, and names what
//! they were shaped from.

use std::borrow::Cow;

use parley::Layout;

use super::{
    ContentSource, EdgeSize, InlineItem, InlineLayout, ShapedText,
    spans::{Edge, has_end, is_spaced},
    text_builder::TextBuilder,
};
use crate::{
    ControlKind, FontEnv, Owner,
    css::values::WhiteSpace,
    layout::{
        style::{extent, style_of},
        text::{LINE_BREAK, QUANTIZE, ShapeKey, TextFonts, text_style},
    },
    style::ComputedStyle,
};

/// The key of what a text will be shaped from, with its digest once that was
/// needed.
pub(in crate::layout) struct KnownKey {
    key: ShapeKey,
    digest: Option<u64>,
}

impl KnownKey {
    pub(in crate::layout) fn new(key: ShapeKey) -> KnownKey {
        KnownKey { key, digest: None }
    }

    pub(in crate::layout) fn key(&self) -> &ShapeKey {
        &self.key
    }

    pub(super) fn digest(&mut self) -> u64 {
        *self.digest.get_or_insert_with(|| self.key.digest())
    }
}

impl InlineLayout {
    /// The key of what the content shapes from.
    pub(in crate::layout) fn key(&self, source: ContentSource<'_>, fonts: &FontEnv) -> ShapeKey {
        let ContentSource { dom, styles, boxes } = source;
        let style = |node: Owner| style_of(styles, node);
        let mut key = ShapeKey::for_root(fonts);
        let root = style(self.style_node);
        key.style(root);
        key.word(field_space(root).map_or(0, |space| 1 + space as u32));
        // Each kind of item starts with a number of its own.
        for item in &self.items {
            match *item {
                InlineItem::Open { node, first } => {
                    let style = style(node);
                    key.word(1 + u32::from(first));
                    key.style(style);
                    key.word(u32::from(has_end(style)) | u32::from(is_spaced(style)) << 1);
                }
                InlineItem::Close { last, .. } => key.word(3 + u32::from(last)),
                InlineItem::Text(node) => {
                    key.word(5);
                    key.text(node.text(dom, styles).unwrap_or(""));
                }
                InlineItem::Br(node) => {
                    key.word(6);
                    key.style(style(node));
                }
                InlineItem::Atomic(id) => {
                    key.word(7);
                    let node = boxes.get(id).node;
                    key.word(node.map_or(0, |node| style(node).vertical_align as u32));
                }
                InlineItem::Absolute(_) => key.word(8),
            }
        }
        key
    }

    /// The length of the content's text, in bytes.
    pub(in crate::layout) fn text_len(
        &self,
        ContentSource { dom, styles, .. }: ContentSource,
    ) -> usize {
        self.items
            .iter()
            .map(|item| match item {
                InlineItem::Text(node) => node.text(dom, styles).unwrap_or("").len(),
                _ => 0,
            })
            .sum()
    }

    /// Shapes the content with `fonts`, whose families are `loaded`.
    ///
    /// `key` is the key of the content if the caller has it already.
    pub(in crate::layout) fn shape(
        &mut self,
        source: ContentSource<'_>,
        fonts: &mut FontEnv,
        loaded: &[String],
        key: Option<KnownKey>,
    ) {
        let key = key.unwrap_or_else(|| KnownKey::new(self.key(source, fonts)));
        self.reset_shaped(key);
        if loaded.is_empty() {
            self.list_unshaped(source);
            return;
        }
        let root = field_line(style_of(source.styles, self.style_node));
        let break_words = field_space(&root) == Some(WhiteSpace::PreWrap);
        let text_fonts = TextFonts::new(fonts, loaded);
        let mut root_style = text_style(&root, 0, text_fonts);
        if break_words {
            root_style.overflow_wrap = parley::OverflowWrap::BreakWord;
        }
        let mut builder = fonts
            .layout
            .tree_builder(fonts.fonts, 1.0, QUANTIZE, &root_style);
        builder.set_line_break_override(Some(LINE_BREAK));
        self.walk(
            source,
            TextBuilder::new(&mut builder, text_fonts, break_words),
        );
        self.shaped.text = builder.build_into(&mut self.shaped.layout);
        self.space = if self.edges.iter().any(|edge| matches!(edge, Edge::Tab(_))) {
            space_advance(&root_style, fonts)
        } else {
            0.0
        };
        self.index_boxes();
    }

    /// Drops what was shaped before, and notes the key of what comes next.
    fn reset_shaped(&mut self, mut key: KnownKey) {
        // The buffers of a long paragraph must not stay with a short label,
        // which the box tree may keep.
        if self.shaped.key.as_ref().is_some_and(|old| !old.short()) && key.key.short() {
            self.shaped = ShapedText::default();
        }
        self.shaped.hash = key.digest();
        self.shaped.key = Some(key.key);
        self.shaped.prepared = None;
        self.forget_measures();
        self.broken = None;
    }

    /// Lists the content where no font is loaded: nothing is shaped, and the
    /// text takes no space.
    fn list_unshaped(&mut self, source: ContentSource<'_>) {
        self.shaped.layout = Layout::new();
        self.shaped.text.clear();
        self.walk(source, TextBuilder::none());
        self.box_index.clear();
        self.sizes = vec![EdgeSize::default(); self.edges.len()];
    }

    /// Finds the inline box of each edge in the new layout. Every box starts
    /// without a size.
    fn index_boxes(&mut self) {
        self.box_index = vec![0; self.edges.len()];
        for (index, inline_box) in self.shaped.layout.inline_boxes().enumerate() {
            if let Some(slot) = self.box_index.get_mut(inline_box.id as usize) {
                *slot = index;
            }
        }
        self.sizes = vec![EdgeSize::default(); self.edges.len()];
    }
}

/// The advance of a space in the style `root`. Letter and word spacing count,
/// as in Chromium.
fn space_advance(root: &parley::TextStyle<'_, '_, u32>, fonts: &mut FontEnv) -> f32 {
    let mut builder = fonts.layout.tree_builder(fonts.fonts, 1.0, QUANTIZE, root);
    builder.push_text(" ");
    let mut space: Layout<u32> = Layout::new();
    builder.build_into(&mut space);
    space.break_all_lines(None);
    extent(space.full_width())
}

/// The kind of the text field whose text a root of the style `style` lays
/// out, if any.
pub(super) fn field_kind(style: &ComputedStyle) -> Option<ControlKind> {
    let kind = style.rare.control.as_ref()?.kind;
    kind.is_text().then_some(kind)
}

/// The `white-space` of a text field's text, if `style` is that of a text
/// field. Fields always preserve spaces; only a textarea can wrap its lines.
fn field_space(style: &ComputedStyle) -> Option<WhiteSpace> {
    if field_kind(style)? == ControlKind::Textarea
        && !matches!(style.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre)
    {
        Some(WhiteSpace::PreWrap)
    } else {
        Some(WhiteSpace::Pre)
    }
}

/// The style of a root's own text: `style`, with the `white-space` of a text
/// field if it is one's.
pub(super) fn field_line(style: &ComputedStyle) -> Cow<'_, ComputedStyle> {
    if let Some(space) = field_space(style)
        && style.white_space != space
    {
        let mut line = style.clone();
        line.white_space = space;
        Cow::Owned(line)
    } else {
        Cow::Borrowed(style)
    }
}
