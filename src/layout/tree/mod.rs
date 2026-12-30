//! The boxes as taffy lays them out.
//!
//! taffy brings the algorithms for blocks, flex containers and out-of-flow
//! boxes, and works on any tree that implements its traits. [`LayoutTree`] is
//! that tree: the boxes of the crate with their computed styles.
//!
//! - `taffy_traits.rs`: the traits.
//! - `inline.rs`: the layout of an inline root, which taffy does not know.
//! - `atomic.rs`: the size of an atomic inline.
//! - `baseline.rs`: the baseline of an atomic inline.

mod atomic;
mod baseline;
mod inline;
mod taffy_traits;

use std::collections::HashMap;

use taffy::{
    BlockContext, LayoutInput, LayoutOutput, NodeId, RunMode, compute_block_layout,
    compute_cached_layout, compute_flexbox_layout, compute_oof_layout,
};

use self::atomic::AtomicKey;
use super::{
    BoxId, BoxKind, BoxTree,
    boxes::Queries,
    inline::EdgeSize,
    lay_out::layout_budget,
    replaced::{self, FlexInputs, Natural},
    scrollbar::thickness,
    slider::{TRACK_LENGTH, natural_height},
    style::{Form, StyleView, atomic_is_flex, gutter, scrolls, style_of},
};
use crate::{
    ControlKind, Owner,
    css::{
        PseudoElement,
        values::{Appearance, Display, Overflow, Position},
    },
    style::{ComputedStyle, Styles},
};

/// The size of a checkbox or radio button in Chromium, in CSS px.
const CHECK_SIZE: f32 = 13.0;

/// A box tree with the styles of its elements, for one run of layout.
pub(super) struct LayoutTree<'a> {
    boxes: &'a mut BoxTree,
    styles: &'a Styles,
    /// How many boxes were computed rather than taken from the cache.
    pub(super) laid_out: u64,
    /// How many boxes may be computed. The ones after that get zero size.
    budget: u64,
    /// How many inline roots had their lines broken.
    pub(super) broken: u64,
    /// The sizes that atomic inlines had in this run.
    ///
    /// Sizing one lays out its content, which sizes the atomic inlines in it
    /// for every constraint. Without this map, the work would grow
    /// exponentially with the nesting.
    atomic_sizes: HashMap<AtomicKey, EdgeSize>,
    /// The inline roots that were measured. Their lines may be broken
    /// otherwise than they were placed.
    pub(super) measured: Vec<BoxId>,
    /// The inputs of the flex containers with replaced items.
    flex: HashMap<BoxId, FlexInputs>,
    /// The boxes that were laid out with the scrollbar of an axis with
    /// `overflow: auto`.
    pub(super) with_bars: Vec<BoxId>,
}

impl<'a> LayoutTree<'a> {
    pub(super) fn new(boxes: &'a mut BoxTree, styles: &'a Styles) -> LayoutTree<'a> {
        LayoutTree {
            boxes,
            styles,
            laid_out: 0,
            budget: layout_budget(),
            broken: 0,
            atomic_sizes: HashMap::new(),
            measured: Vec::new(),
            flex: HashMap::new(),
            with_bars: Vec::new(),
        }
    }

    /// The computed style of the box `id`: that of its element, or the initial
    /// values for an anonymous box.
    fn style(&self, id: BoxId) -> &'a ComputedStyle {
        style_of(self.styles, self.boxes.get(id).node)
    }

    /// The style of the box `node` as taffy reads it.
    fn view(&self, node: NodeId) -> StyleView<'a> {
        let id = BoxId::from(node);
        let layout_box = self.boxes.get(id);
        let style = self.style(id);
        let viewport = self.boxes.viewport.map(|(node, _)| Owner::from(node));
        StyleView {
            style,
            id,
            kind: layout_box.kind,
            root: self.boxes.root() == Some(id),
            bars: layout_box.bars,
            viewport: viewport.is_some() && layout_box.node == viewport,
            gutter: self.gutter(id, style),
            control: self
                .boxes
                .controls
                .get(&id)
                .map(|control| (control.size.width, control.size.height)),
            form: self.form(id, style),
        }
    }

    /// The room that a scrollbar of the box `id` takes, see
    /// [`StyleView::gutter`].
    fn gutter(&self, id: BoxId, style: &ComputedStyle) -> f32 {
        let layout_box = self.boxes.get(id);
        match layout_box.node.and_then(|owner| owner.styled()) {
            Some((node, None)) if scrolls(style, layout_box.kind) => {
                let [across, down] = thickness(self.styles, node, style);
                let vertical = match style.overflow_y {
                    Overflow::Scroll => true,
                    Overflow::Auto => layout_box.bars[1],
                    _ => false,
                };
                if vertical { down } else { across }
            }
            _ => gutter(style),
        }
    }

    /// The form control that the box `id` is of, if any.
    fn form(&self, id: BoxId, style: &ComputedStyle) -> Option<Form> {
        let kind = style.rare.control.as_ref()?.kind;
        if self.boxes.get(id).node?.pseudo().is_some() {
            return None;
        }
        let fits_content = matches!(
            kind,
            ControlKind::Button
                | ControlKind::Text
                | ControlKind::Textarea
                | ControlKind::Password
                | ControlKind::Checkbox
                | ControlKind::Radio
                | ControlKind::Range
                | ControlKind::Select
        ) && style.display == Display::Block
            && style.rare.appearance != Appearance::BaseSelect
            && matches!(style.position, Position::Static | Position::Relative)
            && self.boxes.flex_container(self.styles, id).is_none();
        Some(Form { kind, fits_content })
    }

    /// Lays out the box `node`, or takes the result from its cache.
    fn compute_cached(
        &mut self,
        node: NodeId,
        inputs: LayoutInput,
        block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        // The size of a replaced element also depends on its flex container,
        // which is not in the key of the cache. Computing it costs no more
        // than a look into the cache.
        if self.boxes.get(node.into()).kind == BoxKind::Replaced {
            return self.compute(node, inputs, block_ctx);
        }
        self.note_query(node.into(), inputs);
        compute_cached_layout(self, node, inputs, |tree, node, inputs| {
            tree.compute(node, inputs, block_ctx)
        })
    }

    /// Notes what was asked of the container `id`, for laying it out alone
    /// later. Answers from the cache count too, as different inputs can share
    /// an entry of it.
    fn note_query(&mut self, id: BoxId, inputs: LayoutInput) {
        let layout_box = self.boxes.get_mut(id);
        if !matches!(layout_box.kind, BoxKind::Block | BoxKind::Flex)
            || layout_box.children.is_empty()
        {
            return;
        }
        match inputs.run_mode {
            RunMode::ComputeSize => match layout_box.measured {
                Queries::None => layout_box.measured = Queries::One(inputs),
                Queries::One(old) if old != inputs => layout_box.measured = Queries::Many,
                _ => {}
            },
            RunMode::PerformLayout => {
                let old = layout_box.performed.replace(inputs);
                if old.is_some_and(|old| old != inputs) {
                    layout_box.measured = Queries::Many;
                }
            }
            RunMode::PerformHiddenLayout => layout_box.measured = Queries::Many,
        }
    }

    /// Lays out the box `node` with the algorithm of its kind, and then the
    /// out-of-flow boxes whose containing block it is.
    fn compute(
        &mut self,
        node: NodeId,
        inputs: LayoutInput,
        block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        if self.laid_out >= self.budget {
            self.boxes.out_of_steps = true;
            return LayoutOutput::HIDDEN;
        }
        self.laid_out += 1;
        let id = BoxId::from(node);
        #[cfg(test)]
        super::tests::note_computed(id);
        if self.boxes.get(id).bars != [false; 2] {
            self.with_bars.push(id);
        }
        let flex = match self.boxes.get(id).kind {
            BoxKind::Block => false,
            BoxKind::Flex => true,
            BoxKind::Atomic => atomic_is_flex(self.style(id)),
            BoxKind::InlineRoot => return self.compute_inline(node, inputs),
            BoxKind::Replaced => return self.compute_replaced(id, inputs),
        };
        let mut children = self.boxes.get(id).children.iter();
        if flex && children.any(|&child| self.boxes.get(child).kind == BoxKind::Replaced) {
            self.flex.insert(id, FlexInputs::new(&inputs));
        }
        let mut output = if flex {
            compute_flexbox_layout(self, node, inputs)
        } else {
            compute_block_layout(self, node, inputs, block_ctx)
        };
        if inputs.run_mode == RunMode::PerformLayout {
            compute_oof_layout(self, node, &mut output);
        }
        output
    }

    /// Sizes the replaced element of the box `id`.
    fn compute_replaced(&self, id: BoxId, inputs: LayoutInput) -> LayoutOutput {
        let style = self.style(id);
        let container = self
            .boxes
            .flex_container(self.styles, id)
            .and_then(|(container, style)| Some((style, self.flex.get(&container)?)));
        let natural = self.natural_size(id, style);
        LayoutOutput::from_outer_size(replaced::border_box(style, &natural, &inputs, container))
    }

    /// The size that the replaced element of the box `id` has on its own. That
    /// of a form control is Chromium's.
    fn natural_size(&self, id: BoxId, style: &ComputedStyle) -> Natural {
        match &style.rare.control {
            Some(look) if look.kind == ControlKind::Range => {
                let part = |pseudo| {
                    let node = self.boxes.get(id).node?.node();
                    self.styles.get(node, Some(pseudo))
                };
                let height = natural_height(
                    part(PseudoElement::SliderTrack),
                    part(PseudoElement::SliderThumb),
                );
                Natural::fixed(TRACK_LENGTH, height)
            }
            Some(_) => Natural::fixed(CHECK_SIZE, CHECK_SIZE),
            None => {
                let image = self.boxes.replaced.get(&id).copied().flatten();
                Natural::new(image, style.attribute_ratio())
            }
        }
    }
}
