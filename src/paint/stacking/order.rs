//! Finds the painting order: adds the steps of each unit to the scene.
//!
//! The [module doc](super) describes the order.

use super::{
    Scene, Step,
    layering::{Layering, Unit},
};
use crate::layout::{BoxId, BoxKind};

/// The units that a stacking context paints before and after its normal flow:
/// the contexts and the positioned units in it.
#[derive(Default)]
struct Layers {
    /// The contexts with a negative `z-index`, which comes first.
    negative: Vec<(i32, Unit)>,
    /// The contexts with a `z-index` of 0, and the units with `auto`.
    zero: Vec<Unit>,
    /// The contexts with a positive `z-index`, which comes first.
    positive: Vec<(i32, Unit)>,
}

impl Scene<'_> {
    /// Adds the steps of `unit`, as those of a stacking context if
    /// `is_context`. If a context fades, they are in a group.
    pub(super) fn add_unit(&mut self, unit: Unit, is_context: bool) {
        let (id, span) = match unit {
            Unit::Box(id) => (id, 0),
            Unit::Span(root, span) => (root, span),
        };
        let fades = is_context
            && self
                .group(id, span)
                .is_some_and(|group| group.opacity < 1.0);
        if fades {
            self.parts.steps.push(Step::BeginGroup(id, span));
        }
        self.add_unit_content(unit, is_context);
        if fades {
            self.parts.steps.push(Step::EndGroup(id));
        }
    }

    fn add_unit_content(&mut self, unit: Unit, is_context: bool) {
        self.parts.steps.push(match unit {
            Unit::Box(id) => Step::Box(id),
            Unit::Span(root, span) => Step::Span(root, span),
        });
        let layers = if is_context {
            self.sorted_layers(unit)
        } else {
            Layers::default()
        };
        for &(_, child) in &layers.negative {
            self.add_unit(child, true);
        }
        match unit {
            Unit::Box(id) => {
                self.add_blocks(id);
                self.add_foreground(id);
            }
            Unit::Span(root, span) => self.add_inline_content(root, span),
        }
        for &child in &layers.zero {
            let is_context = matches!(self.layering(child), Layering::Context(_));
            self.add_unit(child, is_context);
        }
        for &(_, child) in &layers.positive {
            self.add_unit(child, true);
        }
    }

    /// Adds the backgrounds and borders of the in-flow blocks in the box `id`.
    fn add_blocks(&mut self, id: BoxId) {
        let layout_box = self.boxes.get(id);
        if layout_box.kind == BoxKind::InlineRoot {
            return;
        }
        for &child in &layout_box.children {
            if self.is_in_flow(child) && !self.is_atomic(child) {
                self.parts.steps.push(Step::Box(child));
                self.add_blocks(child);
            }
        }
    }

    /// Adds the inline content, the images and the flex items in the box `id`.
    fn add_foreground(&mut self, id: BoxId) {
        let layout_box = self.boxes.get(id);
        match layout_box.kind {
            BoxKind::InlineRoot => return self.add_inline_content(id, 0),
            BoxKind::Replaced => return self.parts.steps.push(Step::Replaced(id)),
            _ => {}
        }
        let is_flex = self.is_flex_container(id);
        for &child in &layout_box.children {
            if !self.is_in_flow(child) {
                continue;
            }
            if is_flex {
                self.add_unit(Unit::Box(child), false);
            } else if !self.is_atomic(child) {
                self.add_foreground(child);
            }
        }
    }

    /// Adds what paints in `layer` of the inline root `root`.
    fn add_inline_content(&mut self, root: BoxId, layer: u32) {
        self.parts.steps.push(Step::InlineBoxes(root, layer));
        self.parts.steps.push(Step::Text(root, layer));
        let Some(inline) = self.boxes.inline(root) else {
            return;
        };
        for id in inline.boxes(layer) {
            if self.is_in_flow(id) {
                self.add_unit(Unit::Box(id), false);
            }
        }
    }

    /// The contexts and positioned units that paint in the context of `unit`,
    /// each list in painting order.
    fn sorted_layers(&self, unit: Unit) -> Layers {
        let mut layers = Layers::default();
        self.collect_layers(unit, &mut layers);
        layers
            .negative
            .sort_by_key(|&(z, unit)| (z, self.tree_order(unit)));
        layers.zero.sort_by_key(|&unit| self.tree_order(unit));
        layers
            .positive
            .sort_by_key(|&(z, unit)| (z, self.tree_order(unit)));
        layers
    }

    /// Adds the contexts and positioned units inside `unit` to `layers`, but
    /// not those inside other contexts.
    fn collect_layers(&self, unit: Unit, layers: &mut Layers) {
        let (root, layer) = match unit {
            Unit::Box(id) => (id, 0),
            Unit::Span(root, span) => (root, span),
        };
        match self.boxes.inline(root) {
            Some(inline) => {
                for span in inline.layered_spans(layer) {
                    self.collect_layer(Unit::Span(root, span), layers);
                }
                for id in inline.boxes(layer) {
                    self.collect_layer(Unit::Box(id), layers);
                }
            }
            None => {
                for &child in &self.boxes.get(root).children {
                    self.collect_layer(Unit::Box(child), layers);
                }
            }
        }
    }

    /// Adds `child` to `layers`, and what is inside it unless it makes a
    /// context.
    fn collect_layer(&self, child: Unit, layers: &mut Layers) {
        match self.layering(child) {
            Layering::Context(z) if z < 0 => layers.negative.push((z, child)),
            Layering::Context(0) => layers.zero.push(child),
            Layering::Context(z) => layers.positive.push((z, child)),
            Layering::Auto => {
                layers.zero.push(child);
                self.collect_layers(child, layers);
            }
            Layering::Flow => self.collect_layers(child, layers),
        }
    }
}
