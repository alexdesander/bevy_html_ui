//! Paints text, and what is drawn with the text of a focused field: the
//! selection, the text that an input method composes, and the caret.
//!
//! These positions are not snapped to pixels while they are computed. The
//! renderer places the glyphs.

use super::{Builder, Target, digest::root_digest};
use crate::{
    ControlKind, Owner, Rect,
    css::PseudoElement,
    layout::{BoxId, Caret, Composition, Highlight, InlineLayout},
    paint::{
        InlineKey, Item, Radii, bytes,
        geometry::{hairline, snap},
    },
};

/// How thick the underline of composed text is, in CSS px.
const UNDERLINE: f32 = 1.0;
/// How thick the underline of the clause that is being converted is, in CSS px.
const CLAUSE_UNDERLINE: f32 = 2.0;

/// An inline root whose text is painted.
struct TextRoot<'a> {
    id: BoxId,
    inline: &'a InlineLayout,
    /// The top left corner of its border box, in pixels.
    origin: (f32, f32),
    clip: Option<u32>,
}

impl Builder<'_> {
    /// Paints the text of the inline root `id` that is in `layer`.
    pub(super) fn text(&mut self, id: BoxId, layer: u32) {
        let Some((inline, rect)) = self.scene.inline(id) else {
            return;
        };
        let root = TextRoot {
            id,
            inline,
            origin: (rect.x * self.scale, rect.y * self.scale),
            clip: self.scene.parts.content_clip(id),
        };
        let boxes = self.scene.boxes;
        // The layer 0 is that of the root itself, which holds the text of
        // fields.
        let is_own_layer = layer == 0;
        let selection = boxes.selection.filter(|selection| selection.root == id);
        if is_own_layer && let Some(selection) = selection {
            self.selection(&root, selection);
        }
        if inline.has_text(layer) {
            // The item names the layer, but the digest is that of all layers.
            if let Some(digest @ None) = self.digests.get_mut(id.index()) {
                *digest = Some(root_digest(inline, selection));
            }
            self.push(Item::Text {
                node: match layer {
                    0 => inline.style_node,
                    span => inline.span_node(span).unwrap_or(inline.style_node),
                },
                inline: InlineKey { root: id, layer },
                origin: root.origin,
                clip: root.clip,
                transform: self.space,
            });
        }
        if !is_own_layer {
            return;
        }
        if let Some(composition) = boxes.composition.filter(|text| text.root == id) {
            self.composition(&root, composition);
        }
        if let Some(caret) = boxes.caret.filter(|caret| caret.root == id) {
            self.caret(&root, caret);
        }
    }

    /// Paints the background of the selected text.
    fn selection(&mut self, root: &TextRoot, selection: Highlight) {
        let target = Target {
            node: Owner::pseudo_of(selection.field, PseudoElement::Selection),
            clip: root.clip,
        };
        for (_, rect) in root.inline.selection_rects(selection.start, selection.end) {
            let rect = snap(self.in_pixels(root, rect), 1.0);
            self.fill(target, rect, Radii::default(), selection.background);
        }
    }

    /// Underlines the text that an input method composes.
    fn composition(&mut self, root: &TextRoot, composition: Composition) {
        let target = Target {
            node: Owner::composition_of(composition.field),
            clip: root.clip,
        };
        let lowest = self
            .field_bottom(root, composition)
            .unwrap_or(f32::INFINITY);
        let underlines = [
            (Some(composition.range), UNDERLINE),
            (composition.clause, CLAUSE_UNDERLINE),
        ];
        for (range, thickness) in underlines {
            let Some((start, end)) = range else {
                continue;
            };
            for (_, rect) in root.inline.selection_rects(start, end) {
                let line = Rect {
                    y: rect.y + rect.height - thickness,
                    height: thickness,
                    ..rect
                };
                let mut line = snap(self.in_pixels(root, line), 1.0);
                line.y = line.y.min(lowest - line.height);
                self.fill(target, line, Radii::default(), composition.color);
            }
        }
    }

    /// The bottom of the padding box of the field that `composition` is in, in
    /// pixels. `None` for a `<textarea>`, whose text scrolls down.
    ///
    /// A fallback font can make the line higher than the field. Its padding box
    /// would then clip an underline at the bottom of the line away.
    fn field_bottom(&self, root: &TextRoot, composition: Composition) -> Option<f32> {
        if self.scene.dom.control_kind(composition.field) == Some(ControlKind::Textarea) {
            return None;
        }
        let boxes = self.scene.boxes;
        let field = boxes.get(boxes.box_of(composition.field)?);
        let rect = field.rect?;
        let bottom = rect.y + rect.height - field.layout.border.bottom;
        let below_origin = bottom - boxes.get(root.id).rect?.y;
        Some((root.origin.1 + below_origin * self.scale).round())
    }

    /// Paints the caret. While it blinks off it is painted in a clear color, so
    /// that only the color of this one item changes.
    fn caret(&mut self, root: &TextRoot, caret: Caret) {
        let Some(rect) = root.inline.caret(caret.index, caret.affinity, 1.0) else {
            return;
        };
        let mut color = bytes(caret.color);
        if !caret.on {
            color[3] = 0;
        }
        let rect = self.in_pixels(root, rect);
        self.push(Item::Fill {
            node: Owner::value_of(caret.field),
            rect: Rect {
                x: rect.x.round(),
                y: rect.y.round(),
                width: hairline(self.scale),
                height: rect.height.round(),
            },
            radii: Radii::default(),
            color,
            clip: root.clip,
            transform: self.space,
        });
    }

    /// `rect`, which is in CSS px from the corner of `root`, in pixels of the
    /// current space.
    fn in_pixels(&self, root: &TextRoot, rect: Rect) -> Rect {
        Rect {
            x: root.origin.0 + rect.x * self.scale,
            y: root.origin.1 + rect.y * self.scale,
            width: rect.width * self.scale,
            height: rect.height * self.scale,
        }
    }
}
