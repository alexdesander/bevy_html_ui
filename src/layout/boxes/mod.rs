//! The box tree: the boxes that a styled document generates, with the
//! anonymous boxes that CSS adds around inline content.
//!
//! | File | What it does |
//! | --- | --- |
//! | `content.rs` | sorts the content of an element into blocks and inline runs |
//! | `build.rs` | makes boxes from that |
//! | `update.rs` | builds parts of the tree again after a change |
//! | `invalidate.rs` | marks boxes and text that layout must do again |
//! | `top_layer.rs` | the boxes of open pickers |
//! | `field_marks.rs` | the caret and the selection of the focused text field |
//!
//! # Inline elements split by blocks
//!
//! A block inside an inline element splits it: the parts of the element before
//! and after the block go into anonymous inline roots beside the block (CSS 2
//! section 9.2.1.1). [`BoxTree::split_chain`] lists these elements, and
//! [`BoxTree::split_in`] says which one each such block is in.

mod build;
mod content;
mod field_marks;
mod invalidate;
mod top_layer;
mod update;

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

pub(crate) use field_marks::{Caret, Composition, Highlight};

use super::{
    InlineLayout, Rect, Shaped,
    inline::ShapedText,
    style::{atomic_is_flex, margin},
    text::{ControlSize, ShapeKey},
};
use crate::{
    NodeId, Owner,
    css::values::Overflow,
    style::{ComputedStyle, Styles},
};

/// The boxes of a document, the root first.
///
/// A freed box leaves an empty slot for a later one, so ids do not follow the
/// order of the tree.
#[derive(Default)]
pub(crate) struct BoxTree {
    pub(crate) boxes: Vec<LayoutBox>,
    /// The boxes of elements, by node index, each with the generation of its
    /// node.
    by_node: Vec<Option<(u32, BoxId)>>,
    /// The boxes of pseudo-elements.
    pseudo_boxes: HashMap<Owner, BoxId>,
    /// The inline roots that hold each inline element and text. An element
    /// split by a block is in more than one.
    inline_nodes: HashMap<Owner, Vec<BoxId>>,

    /// The inline elements that blocks split. An element comes after the ones
    /// around it.
    pub(super) split_chain: Vec<SplitElement>,
    /// For each block that splits inline elements, the index in `split_chain`
    /// of the innermost one. The absolutely positioned boxes of such elements
    /// that are in no inline root are listed too.
    pub(super) split_in: HashMap<BoxId, u32>,
    /// For each split element, the smallest rectangle around the anonymous
    /// blocks around its blocks, once placed.
    pub(super) split_areas: HashMap<Owner, Rect>,
    /// The box whose content holds each entry of `split_chain`. `None` once
    /// that content is gone.
    split_owner: Vec<Option<BoxId>>,
    /// The entries of `split_owner` that each box holds.
    split_runs: HashMap<BoxId, Range<usize>>,

    /// The ids of freed boxes, for new ones.
    free: Vec<BoxId>,
    /// The boxes built by the running [`rebuild`](Self::rebuild).
    created: Option<HashSet<BoxId>>,
    /// While a box is filled again, the element boxes of its old content that
    /// can be taken over.
    reusable: HashMap<Owner, BoxId>,

    /// The boxes of replaced elements, with the sizes of the images they show,
    /// if any.
    pub(super) replaced: HashMap<BoxId, Option<(u32, u32)>>,
    /// Whether `replaced` has a new box, for which the size of the image is
    /// not known yet.
    unsized_replaced: bool,
    /// The boxes of the text fields and selects, with their measured sizes.
    pub(super) controls: HashMap<BoxId, MeasuredControl>,

    /// The inline roots whose content needs work before layout.
    pub(super) pending: Vec<(BoxId, Refresh)>,
    /// Boxes without children that have a new style, each after its parent. The
    /// parent may be laid out alone.
    pub(super) restyled: Vec<(Option<BoxId>, BoxId)>,
    /// Shaped texts that short labels had before, in buckets. See
    /// [`InlineLayout::reuse_text`].
    pub(super) recent: Vec<Option<Box<ShapedText>>>,
    /// Whether the document must be laid out: the cache of a box was cleared
    /// since the last layout.
    pub(crate) layout_dirty: bool,
    /// What layout changed since paint last took it.
    pub(crate) changed: LayoutChanges,
    /// How many boxes were built so far.
    pub(crate) built: u64,

    /// Whether elements got no box because they are deeper than
    /// [`MAX_BOX_DEPTH`](crate::limits::MAX_BOX_DEPTH).
    pub(crate) too_deep: bool,
    /// Whether layout reached
    /// [`MAX_LAYOUT_STEPS`](crate::limits::MAX_LAYOUT_STEPS) and left the
    /// other boxes at zero size.
    pub(crate) out_of_steps: bool,

    /// The size of the area that the boxes cover, in CSS px. It is at least
    /// that of the viewport.
    pub(crate) content_size: (f32, f32),
    /// The size of the viewport at the last layout, in CSS px.
    pub(crate) viewport_size: (f32, f32),
    /// If the viewport scrolls, the element whose `overflow` it takes, with
    /// that value, as of the last layout.
    pub(crate) viewport: Option<(NodeId, [Overflow; 2])>,
    /// Whether each axis of the viewport with `overflow: auto` shows a
    /// scrollbar.
    pub(crate) viewport_bars: [bool; 2],
    /// The offsets of the scroll containers that are scrolled, in CSS px. The
    /// root element stands for the viewport.
    pub(crate) scroll_offsets: HashMap<NodeId, (f32, f32)>,

    /// The open selects, each with the box of its `::picker(select)`. No other
    /// box holds a picker, and it is placed against the viewport.
    pub(crate) top_layer: Vec<(NodeId, BoxId)>,
    /// Whether the boxes of the top layer are new since the last layout.
    pub(crate) top_layer_dirty: bool,
    /// The shaped text of the last top layer that closed, for the next one.
    top_layer_shaped: Shaped,

    /// The caret of the focused text field.
    pub(crate) caret: Option<Caret>,
    /// The selection of the focused text field.
    pub(crate) selection: Option<Highlight>,
    /// The text that an input method is composing in the focused text field.
    pub(crate) composition: Option<Composition>,
}

/// Names a box of a [`BoxTree`]. taffy knows the box as the `taffy::NodeId` of
/// the same number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct BoxId(u32);

impl BoxId {
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }

    /// The box at `index`, if the index fits a box id.
    pub(crate) fn from_index(index: usize) -> Option<BoxId> {
        u32::try_from(index).ok().map(BoxId)
    }
}

impl From<BoxId> for taffy::NodeId {
    fn from(id: BoxId) -> taffy::NodeId {
        taffy::NodeId::from(id.index())
    }
}

impl From<taffy::NodeId> for BoxId {
    fn from(id: taffy::NodeId) -> BoxId {
        // taffy only gives back ids that it was given, so they fit.
        BoxId(usize::from(id) as u32)
    }
}

/// How a box lays out its content.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BoxKind {
    /// A block container whose children are block-level boxes.
    Block,
    /// A flex container.
    Flex,
    /// A block container whose content is text and inline-level elements, laid
    /// out in lines. Its children are the atomic inlines and the absolutely
    /// positioned elements in that content.
    InlineRoot,
    /// An atomic inline (`inline-block`, `inline-flex`). It is a block or flex
    /// container inside, and is placed on a line by inline layout.
    Atomic,
    /// A replaced element, such as an image. It has no content, and a size of
    /// its own.
    Replaced,
}

/// A box, with its place in the tree and its layout.
pub(crate) struct LayoutBox {
    pub(crate) kind: BoxKind,
    /// The element or pseudo-element that generated it. `None` for an
    /// anonymous box.
    pub(crate) node: Option<Owner>,
    pub(crate) parent: Option<BoxId>,
    /// In the order that layout takes them, which follows `order` for flex
    /// items.
    pub(crate) children: Vec<BoxId>,
    /// The out-of-flow boxes whose containing block this box is.
    pub(crate) hoisted: Vec<BoxId>,
    /// Whether it is absolutely or fixed positioned.
    pub(crate) out_of_flow: bool,
    /// The depth of its element, as counted toward
    /// [`MAX_BOX_DEPTH`](crate::limits::MAX_BOX_DEPTH).
    depth: usize,
    /// The content of an inline root. It is taken out of the box while inline
    /// layout works on it.
    pub(crate) inline: Option<Box<InlineLayout>>,

    pub(crate) cache: taffy::Cache,
    /// The result of the last layout. The location is relative to the border
    /// box of the parent, or to that of the containing block for an
    /// out-of-flow box.
    pub(crate) layout: taffy::Layout,
    /// The border box in document coordinates, once placed.
    pub(crate) rect: Option<Rect>,
    /// Whether each axis with `overflow: auto` shows a scrollbar: the
    /// horizontal one, then the vertical one.
    pub(crate) bars: [bool; 2],
    /// For an atomic inline, the input its inline root laid it out with to
    /// place it.
    pub(crate) placed_input: Option<taffy::LayoutInput>,
    /// The input of the last full layout since the cache was cleared.
    pub(super) performed: Option<taffy::LayoutInput>,
    /// The other questions that layout asked of this box since the cache was
    /// cleared.
    pub(super) measured: Queries,
}

impl LayoutBox {
    fn new(kind: BoxKind, node: Option<Owner>, out_of_flow: bool, depth: usize) -> LayoutBox {
        LayoutBox {
            kind,
            node,
            parent: None,
            children: Vec::new(),
            hoisted: Vec::new(),
            out_of_flow,
            depth,
            inline: None,
            cache: taffy::Cache::new(),
            layout: taffy::Layout::new(),
            rect: None,
            bars: [false; 2],
            placed_input: None,
            performed: None,
            measured: Queries::None,
        }
    }

    /// Forgets what layout computed for this box.
    pub(super) fn invalidate(&mut self) {
        self.cache.clear();
        self.measured = Queries::None;
        self.performed = None;
        if let Some(inline) = &mut self.inline {
            inline.forget_measures();
        }
    }
}

/// The requests for the size of a box, beside its full layout.
///
/// A box can be laid out alone only if all answers it gave can be checked
/// again. One request is kept for that.
pub(super) enum Queries {
    None,
    One(taffy::LayoutInput),
    Many,
}

/// What a text field or select was measured from, and its size.
#[derive(Default)]
pub(super) struct MeasuredControl {
    pub(super) key: ShapeKey,
    pub(super) size: ControlSize,
}

/// An inline element that a block splits.
#[derive(Clone, Copy)]
pub(crate) struct SplitElement {
    pub(crate) element: Owner,
    /// The index of the split element around it, if there is one.
    pub(crate) parent: Option<u32>,
}

/// What the content of an inline root needs before layout reads it, from the
/// least to the most.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Refresh {
    /// Only colors, decorations or visibility changed.
    Rewalk,
    /// Only the text changed. The boxes around it may keep their layout if it
    /// measures the same.
    Reshape,
    /// Anything may have changed. The text is shaped again unless it shapes
    /// from the same, and the lines are broken again.
    Relayout,
}

/// What layout changed since the last painting.
#[derive(Default)]
pub(crate) struct LayoutChanges {
    /// The inline roots whose content or lines may look different.
    pub(crate) roots: Vec<BoxId>,
    /// The boxes whose size or place may be different.
    pub(crate) boxes: Vec<BoxId>,
    /// Whether anything may have changed, not only what is listed.
    pub(crate) all: bool,
    /// Whether the boxes of the top layer are new.
    pub(crate) top_layer: bool,
}

impl BoxTree {
    pub(crate) fn root(&self) -> Option<BoxId> {
        (!self.boxes.is_empty()).then_some(BoxId(0))
    }

    pub(crate) fn get(&self, id: BoxId) -> &LayoutBox {
        &self.boxes[id.index()]
    }

    pub(crate) fn get_mut(&mut self, id: BoxId) -> &mut LayoutBox {
        &mut self.boxes[id.index()]
    }

    /// The box `id` and the boxes around it, from the inside out.
    pub(super) fn self_and_ancestors(&self, id: BoxId) -> impl Iterator<Item = BoxId> + '_ {
        std::iter::successors(Some(id), |&id| self.get(id).parent)
    }

    /// The box of the element or pseudo-element `owner`, if it has one.
    pub(crate) fn box_of(&self, owner: impl Into<Owner>) -> Option<BoxId> {
        let owner = owner.into();
        if owner.pseudo().is_some() {
            return self.pseudo_boxes.get(&owner).copied();
        }
        let node = owner.node();
        match self.by_node.get(node.index())? {
            Some((generation, id)) if *generation == node.generation() => Some(*id),
            _ => None,
        }
    }

    /// The content and lines of the inline root `id`.
    pub(crate) fn inline(&self, id: BoxId) -> Option<&InlineLayout> {
        self.boxes.get(id.index())?.inline.as_deref()
    }

    /// The inline roots whose content holds the inline element or text
    /// `owner`.
    pub(crate) fn inline_roots(&self, owner: impl Into<Owner>) -> &[BoxId] {
        self.inline_nodes
            .get(&owner.into())
            .map_or(&[], Vec::as_slice)
    }

    /// The inline roots that take the style of the element of the box `id`:
    /// the box itself, or the anonymous ones among its children.
    pub(crate) fn styled_roots(&self, id: BoxId) -> Vec<BoxId> {
        let layout_box = self.get(id);
        let anonymous = layout_box
            .children
            .iter()
            .copied()
            .filter(|&child| self.get(child).node.is_none());
        (layout_box.inline.is_some())
            .then_some(id)
            .into_iter()
            .chain(anonymous)
            .collect()
    }

    /// The flex container that the box `id` is an item of, with its style.
    pub(super) fn flex_container<'a>(
        &self,
        styles: &'a Styles,
        id: BoxId,
    ) -> Option<(BoxId, &'a ComputedStyle)> {
        let layout_box = self.get(id);
        let parent = layout_box.parent.filter(|_| !layout_box.out_of_flow)?;
        let style = styles.of(self.get(parent).node?)?;
        let flex = match self.get(parent).kind {
            BoxKind::Flex => true,
            BoxKind::Atomic => atomic_is_flex(style),
            _ => false,
        };
        flex.then_some((parent, style))
    }

    /// The inline elements that blocks split. An element comes after the ones
    /// around it.
    pub(crate) fn split_elements(&self) -> &[SplitElement] {
        &self.split_chain
    }

    /// The index in [`split_elements`](Self::split_elements) of the innermost
    /// element that the block `id` splits. For an absolutely positioned box
    /// beside such a block, that of the element it is in.
    pub(crate) fn split_by(&self, id: BoxId) -> Option<u32> {
        self.split_in.get(&id).copied()
    }

    /// The smallest rectangle around the anonymous blocks around the blocks
    /// that split the inline element `node`, if any do.
    pub(crate) fn split_area(&self, node: NodeId) -> Option<Rect> {
        self.split_areas.get(&node.into()).copied()
    }

    /// The margins of the box `id`, of the style `style`, in CSS px: top,
    /// right, bottom, left. For boxes that inline layout places; taffy does
    /// not know the margins of those.
    pub(crate) fn inline_margins(&self, id: BoxId, style: &ComputedStyle) -> [f32; 4] {
        let layout_box = self.get(id);
        let layout = &layout_box.layout;
        let basis = match layout_box.placed_input {
            Some(input) => input.parent_size.width,
            None => Some((layout.content_box_width() - layout.scrollbar_size.width).max(0.0)),
        };
        [
            &style.margin_top,
            &style.margin_right,
            &style.margin_bottom,
            &style.margin_left,
        ]
        .map(|value| margin(value, basis))
    }

    /// The number of boxes in use, and the lengths of `inline_nodes`,
    /// `split_chain` and `split_in`.
    #[cfg(test)]
    pub(crate) fn sizes(&self) -> [usize; 4] {
        [
            self.boxes.len() - self.free.len(),
            self.inline_nodes.len(),
            self.split_chain.len(),
            self.split_in.len(),
        ]
    }
}
