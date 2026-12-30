//! Paint layers: the parts of inline content that paint together.
//!
//! An inline element that is relatively positioned or translucent paints in a
//! layer of its own, with what it holds. A layer is named by the span of its
//! element; layer 0 is the root's and holds the rest.

use super::{
    InlineLayout,
    spans::{Edge, Span},
};
use crate::layout::BoxId;

/// Which layer the content of an inline root paints in.
///
/// Each list but the first holds pairs of a layer and something in it, sorted
/// by layer and then in the order of the content.
#[derive(Default)]
pub(super) struct Layers {
    /// The layer of each span. The element of a layer is in that layer.
    pub(super) of_span: Vec<u32>,
    spans: Vec<(u32, u32)>,
    /// The elements with a layer of their own, by the layer around them.
    nested: Vec<(u32, u32)>,
    /// The atomic inlines and absolutely positioned boxes.
    boxes: Vec<(u32, BoxId)>,
}

impl Layers {
    /// Fills the lists from `of_span`.
    pub(super) fn list(&mut self, spans: &[Span], edges: &[Edge]) {
        let layer = |span: u32| self.of_span.get(span as usize).copied().unwrap_or(0);
        self.spans = (0..spans.len() as u32)
            .map(|span| (layer(span), span))
            .collect();
        self.spans.sort_unstable();
        self.nested = (1..)
            .zip(spans.iter().skip(1))
            .filter_map(|(span, kind)| match *kind {
                Span::Element {
                    parent,
                    layered: true,
                    ..
                } => Some((layer(parent), span)),
                _ => None,
            })
            .collect();
        self.nested.sort_unstable();
        self.boxes = edges
            .iter()
            .filter_map(|edge| match *edge {
                Edge::Atomic { id, span, .. } | Edge::Absolute { id, span, .. } => {
                    Some((layer(span), id))
                }
                _ => None,
            })
            .collect();
        self.boxes.sort_by_key(|&(layer, _)| layer);
    }

    /// Fills the lists for a root with nothing but one text, span 1, if it
    /// shows any (`has_text`). Such a root never has nested layers or boxes.
    pub(super) fn list_single_text(&mut self, has_text: bool) {
        self.spans.clear();
        self.spans.push((0, 0));
        if has_text {
            self.spans.push((0, 1));
        }
    }
}

impl InlineLayout {
    /// The inline elements that paint in `layer`, by span, in tree order. The
    /// element of the layer itself is left out.
    pub(crate) fn layer_elements(&self, layer: u32) -> impl Iterator<Item = u32> + '_ {
        self.spans_in(layer)
            .filter(move |&(span, kind)| span != layer && matches!(kind, Span::Element { .. }))
            .map(|(span, _)| span)
    }

    /// The text nodes that paint in `layer`, by span, in tree order.
    pub(crate) fn layer_texts(&self, layer: u32) -> impl Iterator<Item = u32> + '_ {
        self.spans_in(layer)
            .filter(|(_, kind)| matches!(kind, Span::Text { .. }))
            .map(|(span, _)| span)
    }

    /// The elements with a layer of their own directly inside `layer`, by
    /// span, in tree order.
    pub(crate) fn layered_spans(&self, layer: u32) -> impl Iterator<Item = u32> + '_ {
        in_layer(&self.layers.nested, layer)
            .iter()
            .map(|&(_, span)| span)
    }

    /// The atomic inlines and absolutely positioned boxes that paint in
    /// `layer`, in the order of the content.
    pub(crate) fn boxes(&self, layer: u32) -> impl Iterator<Item = BoxId> + '_ {
        in_layer(&self.layers.boxes, layer)
            .iter()
            .map(|&(_, id)| id)
    }

    /// Whether visible text paints in `layer`. Past the span limit, any
    /// visible span may hold text.
    pub(crate) fn has_text(&self, layer: u32) -> bool {
        self.spans_in(layer).any(|(span, kind)| {
            let visible = self.run(span).is_some_and(|run| run.visible);
            visible && (self.crowded || matches!(kind, Span::Text { .. }))
        })
    }

    /// A digest of what the painting order follows from: the nodes of the
    /// spans, and the layers and boxes in them.
    pub(in crate::layout) fn structure(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        for run in &self.runs {
            run.node.hash(&mut hasher);
        }
        self.layers.nested.hash(&mut hasher);
        self.layers.boxes.hash(&mut hasher);
        hasher.finish()
    }

    fn spans_in(&self, layer: u32) -> impl Iterator<Item = (u32, Span)> + '_ {
        in_layer(&self.layers.spans, layer)
            .iter()
            .filter_map(|&(_, span)| Some((span, self.span(span)?)))
    }
}

/// The entries of `sorted`, a list of [`Layers`], that are in `layer`.
fn in_layer<T>(sorted: &[(u32, T)], layer: u32) -> &[(u32, T)] {
    let start = sorted.partition_point(|&(at, _)| at < layer);
    let end = sorted.partition_point(|&(at, _)| at <= layer);
    &sorted[start..end]
}
