//! Makes the boxes of elements and fills them with their content.

use super::{
    BoxId, BoxKind, BoxTree, LayoutBox, MeasuredControl, Refresh,
    content::{BlockPiece, Pending, Piece, block_content, is_white_space},
};
use crate::{
    ControlKind, Dom, Owner,
    css::values::{Appearance, Display, Position},
    layout::{InlineLayout, inline::InlineItem},
    limits::MAX_BOX_DEPTH,
    style::{ComputedStyle, OwnerKind, Styles},
};

impl BoxTree {
    /// The boxes that `dom` generates with `styles`.
    ///
    /// No box comes from an element with `display: none` or anything in it,
    /// from white space between boxes that collapses away, or from an element
    /// deeper than [`MAX_BOX_DEPTH`].
    pub(crate) fn build(dom: &Dom, styles: &Styles) -> BoxTree {
        let mut tree = BoxTree {
            layout_dirty: true,
            ..BoxTree::default()
        };
        if let Some(root) = dom.document_element()
            && let Some(style) = styles.get(root, None)
            && style.display != Display::None
        {
            tree.element(dom, styles, root.into(), style, 1, false);
        }
        tree
    }

    /// Adds an empty box, in the slot of a freed one if there is any.
    pub(super) fn push(
        &mut self,
        kind: BoxKind,
        node: Option<Owner>,
        out_of_flow: bool,
        depth: usize,
    ) -> BoxId {
        self.built += 1;
        let layout_box = LayoutBox::new(kind, node, out_of_flow, depth);
        let id = match self.free.pop() {
            Some(id) => {
                *self.get_mut(id) = layout_box;
                id
            }
            None => {
                self.boxes.push(layout_box);
                BoxId(self.boxes.len() as u32 - 1)
            }
        };
        if let Some(created) = &mut self.created {
            created.insert(id);
        }
        if let Some(owner) = node.filter(|owner| owner.pseudo().is_some()) {
            self.pseudo_boxes.insert(owner, id);
        } else if let Some(node) = node.map(Owner::node) {
            let index = node.index();
            if index >= self.by_node.len() {
                self.by_node.resize(index + 1, None);
            }
            self.by_node[index] = Some((node.generation(), id));
        }
        id
    }

    /// The box of an element at `depth`, with everything in it. The `display`
    /// of the element must not be `none`.
    ///
    /// `atomic` says whether it is an inline-level element in inline content.
    /// While a box is filled again, the element keeps its old box if that was
    /// at the same depth and in the same kind of place.
    fn element(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        node: Owner,
        style: &ComputedStyle,
        depth: usize,
        atomic: bool,
    ) -> BoxId {
        if let Some(&id) = self.reusable.get(&node) {
            let layout_box = self.get(id);
            let placed_alike = layout_box.kind == BoxKind::Replaced
                || (layout_box.kind == BoxKind::Atomic) == atomic;
            if layout_box.depth == depth && placed_alike {
                self.reusable.remove(&node);
                return id;
            }
        }
        let id = self.push(BoxKind::Block, Some(node), is_out_of_flow(style), depth);
        self.fill(dom, styles, id, node, style, atomic);
        id
    }

    /// Whether an element at `depth` gets a box. Notes if one does not.
    pub(super) fn fits(&mut self, depth: usize) -> bool {
        self.too_deep |= depth > MAX_BOX_DEPTH;
        depth <= MAX_BOX_DEPTH
    }

    /// Gives the empty box `id` of the element `node` its kind and content.
    /// `atomic` is as for [`element`](Self::element).
    pub(super) fn fill(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        id: BoxId,
        node: Owner,
        style: &ComputedStyle,
        atomic: bool,
    ) {
        if node.is_img(dom) {
            self.get_mut(id).kind = BoxKind::Replaced;
            self.replaced.insert(id, None);
            self.unsized_replaced = true;
            return;
        }
        match control_box(node, style) {
            ControlBox::Replaced => {
                self.get_mut(id).kind = BoxKind::Replaced;
                return;
            }
            ControlBox::Measured => {
                self.controls.insert(id, MeasuredControl::default());
            }
            ControlBox::Plain => {}
        }
        if matches!(style.display, Display::Flex | Display::InlineFlex) {
            self.get_mut(id).kind = if atomic {
                BoxKind::Atomic
            } else {
                BoxKind::Flex
            };
            let depth = self.content_depth(id, atomic);
            let children = self.flex_items(dom, styles, node, depth);
            self.set_children(id, children);
        } else {
            self.fill_block(dom, styles, id, node, style, atomic);
        }
    }

    /// The depth of the children of the box `id`. An atomic inline counts as
    /// two levels, as inline layout comes between it and the box around it.
    fn content_depth(&self, id: BoxId, atomic: bool) -> usize {
        self.get(id).depth + 1 + usize::from(atomic)
    }

    /// Gives the block container `id` of the element `node` its kind and
    /// content.
    fn fill_block(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        id: BoxId,
        node: Owner,
        style: &ComputedStyle,
        atomic: bool,
    ) {
        let depth = self.content_depth(id, atomic);
        let first_split = self.split_chain.len();
        let mut pieces = block_content(dom, styles, node, depth, &mut self.split_chain);
        let splits = first_split..self.split_chain.len();
        if !splits.is_empty() {
            self.split_owner
                .extend(std::iter::repeat_n(Some(id), splits.len()));
            self.split_runs.insert(id, splits);
        }
        // The line of a text field or select is an inline root of its own,
        // which layout centers. It exists also without text, for the caret.
        let has_line = has_inner_line(node, style);
        if has_line && pieces.is_empty() {
            let value = Owner::value_of(node.node());
            pieces.push(Piece::Inline(vec![Pending::Text(value)]));
        }
        let only_inline = matches!(pieces.as_slice(), [Piece::Inline(_)]) && !has_line;
        let kind = match (atomic, only_inline) {
            (true, _) => BoxKind::Atomic,
            (false, true) => BoxKind::InlineRoot,
            (false, false) => BoxKind::Block,
        };
        self.get_mut(id).kind = kind;
        let mut children = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Block(BlockPiece {
                    node: child,
                    depth,
                    split,
                }) => {
                    if let Some(style) = styles.of(child)
                        && self.fits(depth)
                    {
                        let block = self.element(dom, styles, child, style, depth, false);
                        children.push(block);
                        if let Some(index) = split {
                            self.split_in.insert(block, index);
                        }
                    }
                }
                Piece::Inline(run) if kind == BoxKind::InlineRoot => {
                    children = self.inline_content(dom, styles, id, node, &run);
                }
                Piece::Inline(run) => {
                    children.push(self.anonymous_root(dom, styles, node, &run, depth));
                }
            }
        }
        self.set_children(id, children);
    }

    fn set_children(&mut self, id: BoxId, children: Vec<BoxId>) {
        for &child in &children {
            self.get_mut(child).parent = Some(id);
        }
        self.get_mut(id).children = children;
    }

    /// An anonymous inline root at `depth` that holds `run`. Its text takes the
    /// style of `style_node`.
    fn anonymous_root(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        style_node: Owner,
        run: &[Pending],
        depth: usize,
    ) -> BoxId {
        let root = self.push(BoxKind::InlineRoot, None, false, depth);
        let boxes = self.inline_content(dom, styles, root, style_node, run);
        self.set_children(root, boxes);
        root
    }

    /// Gives the inline root `root` the content `run`, whose text takes the
    /// style of `style_node`. Returns the boxes of the atomic inlines and
    /// absolutely positioned elements in it.
    fn inline_content(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        root: BoxId,
        style_node: Owner,
        run: &[Pending],
    ) -> Vec<BoxId> {
        let mut items = Vec::with_capacity(run.len());
        let mut boxes = Vec::new();
        for &pending in run {
            let item = match pending {
                Pending::Open(node, first) => InlineItem::Open { node, first },
                Pending::Close(node, last) => InlineItem::Close { node, last },
                Pending::Text(node) => InlineItem::Text(node),
                Pending::Br(node) => InlineItem::Br(node),
                Pending::Atomic(node, depth) | Pending::Absolute(node, depth, _) => {
                    let Some(style) = styles.of(node) else {
                        continue;
                    };
                    if !self.fits(depth) {
                        continue;
                    }
                    let atomic = matches!(pending, Pending::Atomic(..));
                    let id = self.element(dom, styles, node, style, depth, atomic);
                    boxes.push(id);
                    if atomic {
                        InlineItem::Atomic(id)
                    } else {
                        InlineItem::Absolute(id)
                    }
                }
            };
            if let InlineItem::Open { node, .. } | InlineItem::Text(node) | InlineItem::Br(node) =
                item
            {
                let roots = self.inline_nodes.entry(node).or_default();
                if roots.last() != Some(&root) {
                    roots.push(root);
                }
            }
            items.push(item);
        }
        self.get_mut(root).inline = Some(Box::new(InlineLayout::new(items, style_node)));
        self.pending.push((root, Refresh::Relayout));
        boxes
    }

    /// The items of the flex container `node`, whose children are at `depth`,
    /// sorted by `order`.
    ///
    /// Each child element with a box is an item. Each run of text between them
    /// that is not all white space is an item too, in an anonymous inline root.
    fn flex_items(&mut self, dom: &Dom, styles: &Styles, node: Owner, depth: usize) -> Vec<BoxId> {
        let mut items: Vec<(i32, BoxId)> = Vec::new();
        let mut text = TextRun::default();
        for child in node.children(dom, styles) {
            match child.kind(dom, styles) {
                Some(OwnerKind::Text(content)) => {
                    text.items.push(Pending::Text(child));
                    text.renders |= !content.chars().all(is_white_space);
                }
                Some(OwnerKind::Element) => {
                    // An element without a box does not end the run of text
                    // around it.
                    let Some(style) = styles
                        .of(child)
                        .filter(|style| style.display != Display::None)
                    else {
                        continue;
                    };
                    let run = std::mem::take(&mut text);
                    items.extend(self.text_item(dom, styles, node, run, depth));
                    if !self.fits(depth) {
                        continue;
                    }
                    // Out-of-flow children are no flex items and have no
                    // `order`.
                    let order = if is_out_of_flow(style) {
                        0
                    } else {
                        style.order
                    };
                    let id = self.element(dom, styles, child, style, depth, false);
                    items.push((order, id));
                }
                None => {}
            }
        }
        items.extend(self.text_item(dom, styles, node, text, depth));
        items.sort_by_key(|&(order, _)| order);
        items.into_iter().map(|(_, id)| id).collect()
    }

    /// The item of the flex container `node` for the text `run`, with its
    /// `order`, if it renders anything.
    fn text_item(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        node: Owner,
        run: TextRun,
        depth: usize,
    ) -> Option<(i32, BoxId)> {
        run.renders
            .then(|| (0, self.anonymous_root(dom, styles, node, &run.items, depth)))
    }
}

/// The texts between two elements of a flex container.
#[derive(Default)]
struct TextRun {
    items: Vec<Pending>,
    /// Whether they are not all white space.
    renders: bool,
}

fn is_out_of_flow(style: &ComputedStyle) -> bool {
    matches!(style.position, Position::Absolute | Position::Fixed)
}

/// What kind of box a form control gets.
enum ControlBox {
    /// A replaced box, whose look paint draws.
    Replaced,
    /// A container whose size without a `width` or `height` is measured from
    /// its font.
    Measured,
    /// A container like that of any other element.
    Plain,
}

/// The kind of box of the element `node` as a form control.
fn control_box(node: Owner, style: &ComputedStyle) -> ControlBox {
    let Some(look) = style
        .rare
        .control
        .as_ref()
        .filter(|_| node.pseudo().is_none())
    else {
        return ControlBox::Plain;
    };
    match look.kind {
        ControlKind::Range => ControlBox::Replaced,
        ControlKind::Checkbox | ControlKind::Radio if style.rare.appearance.is_auto() => {
            ControlBox::Replaced
        }
        // A select with `appearance: base-select` is a flex container of its
        // label and icon.
        ControlKind::Select if style.rare.appearance == Appearance::BaseSelect => ControlBox::Plain,
        ControlKind::Text | ControlKind::Textarea | ControlKind::Password | ControlKind::Select => {
            ControlBox::Measured
        }
        _ => ControlBox::Plain,
    }
}

/// Whether the element `node` shows its text in a line of its own inside its
/// box: a text field, or a select with `appearance: auto`.
fn has_inner_line(node: Owner, style: &ComputedStyle) -> bool {
    node.pseudo().is_none()
        && style.rare.control.as_ref().is_some_and(|look| {
            look.kind.is_text()
                || look.kind == ControlKind::Select && style.rare.appearance.is_auto()
        })
}
