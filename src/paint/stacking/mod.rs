//! The painting order of a laid-out document, and what moves and clips each
//! part of it.
//!
//! Painting and hit testing both walk the [`Step`]s of a [`Scene`]: painting
//! from the first to the last, hit testing from the last to the first.
//!
//! # The order
//!
//! The order is that of CSS 2 appendix E. A stacking context paints:
//!
//! 1. its own background and border,
//! 2. the contexts in it with a negative `z-index`,
//! 3. the backgrounds and borders of the in-flow blocks in it,
//! 4. its inline content, images and flex items,
//! 5. its positioned descendants with `z-index: auto` and the contexts with
//!    `z-index: 0`,
//! 6. the contexts with a positive `z-index`.
//!
//! Within each step the order is that of the tree, with flex items in the
//! order that their `order` gives.
//!
//! What makes a context:
//!
//! - a positioned box or a flex item with an integer `z-index`,
//! - a transformed box, which also makes a [`Space`] for itself and its
//!   content,
//! - an element with an `opacity` below 1, which also makes a group of all that
//!   it paints.
//!
//! A flex item, an atomic inline and a positioned element with `z-index: auto`
//! paint as a unit as well, but make no context: the positioned descendants and
//! contexts in them belong to the context around them.
//!
//! Stacking follows the box tree, but clipping follows containing blocks. So a
//! clip does not reach an absolutely positioned box whose containing block is
//! outside of the clipping box.
//!
//! There are two simplifications:
//!
//! - Within one layer of an inline root, all backgrounds and borders of inline
//!   elements paint first, then all text, then the atomic inlines.
//! - An inline element that is relatively positioned or fades is a unit with
//!   its own layer of the inline root. A block that splits such an element
//!   paints in the normal flow around it, or fades as a group of its own.
//!
//! # Files
//!
//! | File | What it holds |
//! | --- | --- |
//! | `parts` | [`SceneParts`], the data of a scene without the document |
//! | `kept` | [`KeptScene`], the view of a kept scene for hit testing |
//! | `place` | finds the space and the clip of each box |
//! | `spaces` | the spaces that transforms and scrolling make |
//! | `clips` | the clips that `overflow` makes |
//! | `layering` | which boxes and inline elements stack, and how |
//! | `order` | finds the painting order |
//! | `tree_order` | the order of the tree, to sort contexts by |
//! | `top_layer` | the part of a scene that belongs to open pickers |

mod clips;
mod kept;
mod layering;
mod order;
mod parts;
mod place;
mod spaces;
mod top_layer;
mod tree_order;

use std::{cell::OnceCell, time::Duration};

pub(crate) use kept::KeptScene;
pub(super) use layering::Group;
pub(crate) use parts::SceneParts;
pub(super) use parts::ViewportBars;
pub(super) use spaces::{SceneBars, Space};

use crate::{
    Dom, NodeId, Owner, Rect,
    css::values::Visibility,
    layout::{BoxId, BoxTree, InlineLayout, viewport_bars},
    style::{ComputedStyle, Styles},
};
use layering::Unit;
use parts::BoxPlace;
use tree_order::TreeOrder;

/// One step of the painting order: a box or an inline element and which part
/// of it paints, or the start or end of a group.
///
/// Some steps have a second number, the span of an inline element. It says
/// which layer of an inline root the step is about, see
/// [`InlineKey`](super::InlineKey). It is 0 for the root's own layer, and for a
/// group that is a box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    /// The background and border of a box.
    Box(BoxId),
    /// The content of a replaced element, such as the image of an `<img>`.
    Replaced(BoxId),
    /// The background and border of the inline element that a layer of an
    /// inline root belongs to, on each of its lines.
    Span(BoxId, u32),
    /// The backgrounds and borders of the inline elements in a layer of an
    /// inline root, except those of the element that the layer belongs to.
    InlineBoxes(BoxId, u32),
    /// The text of a layer of an inline root.
    Text(BoxId, u32),
    /// The start of the group of a box, or of an inline element.
    BeginGroup(BoxId, u32),
    /// The end of the group that began last.
    EndGroup(BoxId),
}

impl Step {
    /// The box that the step paints, or the inline root whose content it
    /// paints.
    pub(super) fn owner(self) -> BoxId {
        match self {
            Step::Box(id)
            | Step::Replaced(id)
            | Step::Span(id, _)
            | Step::InlineBoxes(id, _)
            | Step::Text(id, _)
            | Step::BeginGroup(id, _)
            | Step::EndGroup(id) => id,
        }
    }

    /// Whether it starts or ends a group, and paints nothing itself.
    pub(super) fn is_group(self) -> bool {
        matches!(self, Step::BeginGroup(..) | Step::EndGroup(_))
    }
}

/// The painting order, spaces and clips of a laid-out document, together with
/// the document. Painting walks it.
///
/// Between two paints only its [`SceneParts`] are kept, as the document can
/// change.
pub(crate) struct Scene<'a> {
    pub(super) dom: &'a Dom,
    pub(super) boxes: &'a BoxTree,
    pub(super) styles: &'a Styles,
    pub(super) parts: SceneParts,
    /// The order that contexts are sorted by. It is found when the first two
    /// have to be sorted.
    tree_order: OnceCell<TreeOrder>,
    /// The time of the document's clock, which moves an indeterminate
    /// progress in its default look.
    pub(super) time: Duration,
}

#[cfg(test)]
thread_local! {
    /// How many scenes [`Scene::new`] built on this thread.
    pub(crate) static SCENES_BUILT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl<'a> Scene<'a> {
    /// The scene of `boxes`, laid out from `dom` with `styles`, at `scale`
    /// pixels per CSS px.
    pub(crate) fn new(
        dom: &'a Dom,
        boxes: &'a BoxTree,
        styles: &'a Styles,
        scale: f32,
    ) -> Scene<'a> {
        #[cfg(test)]
        SCENES_BUILT.set(SCENES_BUILT.get() + 1);
        let count = boxes.boxes.len();
        let mut containers = vec![None; count];
        for (index, layout_box) in boxes.boxes.iter().enumerate() {
            for child in &layout_box.hoisted {
                containers[child.index()] = BoxId::from_index(index);
            }
        }
        let parts = SceneParts {
            places: vec![BoxPlace::default(); count],
            ..SceneParts::default()
        };
        let mut scene = Scene::from_parts(dom, boxes, styles, parts);
        scene.parts.canvas = scene.canvas_element();
        scene.find_split_opacities();
        scene.parts.layerings = (0..count)
            .filter_map(BoxId::from_index)
            .map(|id| scene.style_layering(Unit::Box(id)))
            .collect();

        scene.place_boxes(boxes.root().into_iter().collect(), &containers, scale);
        if let Some(html) = dom.document_element()
            && let Some(bars) = viewport_bars(boxes, dom, styles)
        {
            scene.parts.viewport_bars = Some(ViewportBars {
                bars: scene.add_bars(None, html, bars, scale),
                styles: styles.bars(html).cloned().map(Box::new),
            });
        }
        scene.place_top_layer(&containers, scale);

        if let Some(root) = boxes.root() {
            scene.add_unit(Unit::Box(root), true);
        }
        scene.parts.top.steps = scene.parts.steps.len();
        scene.add_top_layer();
        scene
    }

    /// The scene of `parts`, with the document that they were taken from. Its
    /// order, clips and spaces must not have changed since.
    pub(super) fn from_parts(
        dom: &'a Dom,
        boxes: &'a BoxTree,
        styles: &'a Styles,
        parts: SceneParts,
    ) -> Scene<'a> {
        Scene {
            dom,
            boxes,
            styles,
            parts,
            tree_order: OnceCell::new(),
            time: Duration::ZERO,
        }
    }

    /// The scene without the document. [`from_parts`](Self::from_parts) puts
    /// the two together again.
    pub(crate) fn into_parts(self) -> SceneParts {
        self.parts
    }

    /// Whether the place and size of the box `id` decide about more than the
    /// box itself: whether it clips its content or is transformed.
    ///
    /// This looks at the style rather than at the spaces of the scene. A
    /// transform such as `translate(50%)` changes nothing at a width of 0 and
    /// then makes no space, but it may at another width.
    pub(super) fn clips_or_moves(&self, id: BoxId) -> bool {
        let place = self.parts.place(id);
        place.content_clip != place.clip
            || self.style(id).is_some_and(ComputedStyle::is_transformed)
    }

    /// The border box of the box `id` in CSS px of its space. `None` before it
    /// is laid out.
    pub(super) fn rect(&self, id: BoxId) -> Option<Rect> {
        self.parts.rect(self.boxes, id)
    }

    /// The style of the element of the box `id`, if it has one.
    pub(super) fn style(&self, id: BoxId) -> Option<&'a ComputedStyle> {
        self.styles.of(self.boxes.get(id).node?)
    }

    /// The style of `node`, if it is visible.
    pub(super) fn visible_style(&self, node: Owner) -> Option<&'a ComputedStyle> {
        visible_style(self.styles, node)
    }

    /// The element of the box `id`, its [border box](Self::rect) and its
    /// style, if it is laid out and visible.
    pub(super) fn visible_box(&self, id: BoxId) -> Option<(Owner, Rect, &'a ComputedStyle)> {
        let node = self.boxes.get(id).node?;
        let rect = self.rect(id)?;
        Some((node, rect, self.visible_style(node)?))
    }

    /// The inline layout of the inline root `root` and its
    /// [border box](Self::rect), once laid out.
    pub(super) fn inline(&self, root: BoxId) -> Option<(&'a InlineLayout, Rect)> {
        Some((self.boxes.inline(root)?, self.rect(root)?))
    }

    /// The element whose background paints the canvas: `html` if it has a
    /// background, else `body`.
    fn canvas_element(&self) -> Option<NodeId> {
        let has_background = |node: NodeId| {
            self.boxes.box_of(node).is_some()
                && self
                    .styles
                    .get(node, None)
                    .is_some_and(ComputedStyle::has_background)
        };
        let html = self.dom.document_element()?;
        if has_background(html) {
            return Some(html);
        }
        let body = self.dom.body()?;
        (self.dom.parent(body) == Some(html) && has_background(body)).then_some(body)
    }
}

/// The style of `node`, if it is visible.
fn visible_style(styles: &Styles, node: Owner) -> Option<&ComputedStyle> {
    styles
        .of(node)
        .filter(|style| style.visibility == Visibility::Visible)
}
