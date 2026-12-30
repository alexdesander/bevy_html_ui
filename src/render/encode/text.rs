//! Encodes text items.

use glam::Vec2;

use super::{
    color::{encoded_color, linear_color},
    item::Encoder,
    tables::block_record,
};
use crate::{
    Document, Rect,
    layout::{DecorationLine, InlineLayout},
    paint::{InlineKey, Item, PaintedDecoration, PaintedRun},
    render::text::{
        GlyphCache, GlyphInstance,
        emit::{RunPlacement, push_run, rect_instance},
    },
};

impl Encoder<'_> {
    /// Adds the glyphs and decorations of a text item, in one block. Text that
    /// draws nothing adds nothing.
    pub(super) fn text(&mut self, item: &Item) {
        let Item::Text {
            inline,
            origin,
            clip,
            transform,
            ..
        } = item
        else {
            return;
        };
        let snaps = self.list.snaps(item);
        let first = self.encoded.glyphs.len();
        let mut output = RunOutput {
            instances: &mut self.encoded.glyphs,
            glyphs: self.glyphs,
            hinted: self.hinting && snaps,
        };
        if let Some(layout) = runs_in_order(self.document, *inline) {
            let scale = self.document.viewport().scale;
            for (_, run) in layout.text_runs() {
                output.push(&PaintedRun::new(run, *origin, scale, snaps));
            }
        } else {
            let root = inline.root.index();
            if root >= self.roots.len() {
                self.roots.resize_with(root + 1, || None);
            }
            let sorted = self.roots[root]
                .get_or_insert_with(|| self.document.text_runs(inline.root, *origin, snaps));
            for run in sorted.of(*inline) {
                output.push(run);
            }
        }
        // Text can be without ink, such as the space between two inline
        // blocks. A batch for it would split the quads around it.
        if self.encoded.glyphs.len() > first {
            self.finish_text(first, *clip, *transform);
        }
    }

    /// Puts the glyphs from `first` on into a new block, and adds them to the
    /// batches.
    fn finish_text(&mut self, first: usize, clip: Option<u32>, transform: Option<u32>) {
        let encoded = &mut self.encoded;
        let block = encoded.blocks.len() as u32;
        let chain = clip
            .and_then(|index| encoded.clips.get(index as usize))
            .map_or(0, |clip| clip.chain);
        encoded
            .blocks
            .push(block_record(self.list, &encoded.clips, clip, transform));
        for instance in &mut encoded.glyphs[first..] {
            instance.block = block;
            instance.clip = chain;
        }
        encoded.batch_glyphs(first as u32..encoded.glyphs.len() as u32);
    }
}

/// The layout of the item `inline` if its runs need no sorting: a single item
/// shows all of them, and none of the text is selected. They can then be
/// encoded while they are placed.
fn runs_in_order(document: &Document, inline: InlineKey) -> Option<&InlineLayout> {
    let layout = document.inline(inline)?;
    let selection = &document.boxes.selection;
    let in_order = inline.layer == 0
        && layout.layered_spans(0).next().is_none()
        && selection
            .as_ref()
            .is_none_or(|selection| selection.root != inline.root);
    in_order.then_some(layout)
}

/// Where the instances of text runs go.
struct RunOutput<'a> {
    instances: &'a mut Vec<GlyphInstance>,
    glyphs: &'a mut GlyphCache,
    hinted: bool,
}

impl RunOutput<'_> {
    /// Adds a run. Underlines are below its glyphs, and lines through the text
    /// above them (CSS Text Decoration 3, painting order).
    fn push(&mut self, run: &PaintedRun) {
        self.decorations(run, DecorationLine::Underline);
        self.run_glyphs(run);
        self.decorations(run, DecorationLine::LineThrough);
    }

    fn decorations(&mut self, run: &PaintedRun, line: DecorationLine) {
        for decoration in &run.decorations {
            if decoration.line == line {
                self.instances
                    .push(decoration_instance(decoration, self.glyphs));
            }
        }
    }

    fn run_glyphs(&mut self, run: &PaintedRun) {
        let first = self.instances.len();
        let glyph_run = &run.glyph_run;
        let placement = RunPlacement {
            origin: Vec2::from(run.origin),
            start: Vec2::new(glyph_run.offset(), glyph_run.baseline()),
            scale: run.scale,
        };
        push_run(
            self.instances,
            glyph_run,
            placement,
            encoded_color(run.color),
            linear_color(run.color),
            self.hinted,
            self.glyphs,
        );
        if let Some(selected) = &run.selected {
            color_selected(
                &mut self.instances[first..],
                &selected.spans,
                encoded_color(selected.color),
            );
        }
    }
}

/// Gives `color` to the glyphs that start in one of `spans`. Color glyphs keep
/// their colors.
fn color_selected(glyphs: &mut [GlyphInstance], spans: &[(f32, f32)], color: [f32; 4]) {
    // A glyph starts where its caret stands, except for rounding.
    const ROUNDING: f32 = 0.01;
    for glyph in glyphs {
        let x = glyph.origin[0];
        let selected = || {
            spans
                .iter()
                .any(|&(start, end)| x >= start - ROUNDING && x < end - ROUNDING)
        };
        if glyph.flags & GlyphInstance::COLOR_LAYER == 0 && selected() {
            glyph.color = color;
        }
    }
}

/// The rectangle of an underline or a line through the text.
fn decoration_instance(decoration: &PaintedDecoration, glyphs: &GlyphCache) -> GlyphInstance {
    let Rect {
        x,
        y,
        width,
        height,
    } = decoration.rect;
    rect_instance(
        encoded_color(decoration.color),
        [x, y, width, height],
        glyphs.data(),
    )
}
