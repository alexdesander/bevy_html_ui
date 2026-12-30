//! Relayout: lays out a changed box alone, where the boxes around it can keep
//! their layout.
//!
//! Without this, a change clears the cache of a box and of all boxes around
//! it up to the root, and layout goes through all of those again. Here a box
//! is laid out with the inputs of its last layout. If the result reads the
//! same to its parent, nothing around it changes.
//!
//! There are two cases: [`relayout_reshaped`](BoxTree::relayout_reshaped) for
//! a text among blocks, and [`relayout_parent`](BoxTree::relayout_parent) for
//! the items of a simple flex container.

use taffy::{LayoutInput, LayoutPartialTree};

use super::{
    BoxId, BoxKind, BoxTree, LayoutChanges, LayoutWork, Rect,
    boxes::Queries,
    shaping::Reshaped,
    style::{scrolls, style_of},
};
use crate::style::Styles;

impl BoxTree {
    /// Lays out the boxes that changed alone where that is possible: the
    /// inline roots `reshaped`, whose text changed, and the boxes with a new
    /// style. The other ones are invalidated, so that the whole document is
    /// laid out.
    pub(super) fn relayout_changed(
        &mut self,
        reshaped: Vec<Reshaped>,
        styles: &Styles,
        work: &mut LayoutWork,
    ) {
        let dirty = self.layout_dirty;
        let mut changed = std::mem::take(&mut self.restyled);
        for Reshaped { id, previous } in reshaped {
            if let Some(previous) = previous
                && let Some(inline) = &mut self.get_mut(id).inline
                && inline.remeasure(styles, previous, work)
            {
                continue;
            }
            changed.push((self.get(id).parent, id));
        }
        // Each parent is laid out once, for all of its changed children.
        changed.sort_unstable_by_key(|&(parent, _)| parent.map(BoxId::index));
        for siblings in changed.chunk_by(|a, b| a.0 == b.0) {
            if let Some(parent) = siblings[0].0
                && self.relayout_parent(parent, siblings, styles, work)
            {
                continue;
            }
            for &(_, id) in siblings {
                if dirty || self.get(id).inline.is_none() {
                    self.invalidate(id);
                } else {
                    self.relayout_reshaped(id, styles, work);
                }
            }
        }
    }

    /// Lays out the box `parent` alone after its children `changed`. Returns
    /// whether the boxes around it can keep their layout.
    ///
    /// They can if it is a simple container (see
    /// [`is_simple_container`](Self::is_simple_container)) and answers all
    /// that was asked of it as before: the final layout, and at most one
    /// request for its size.
    fn relayout_parent(
        &mut self,
        parent: BoxId,
        changed: &[(Option<BoxId>, BoxId)],
        styles: &Styles,
        work: &mut LayoutWork,
    ) -> bool {
        if self.layout_dirty
            || !self.split_chain.is_empty()
            || !self.top_layer.is_empty()
            || self.viewport_bars != [false; 2]
        {
            return false;
        }
        let container = self.get(parent);
        let (Some(input), Some(rect)) = (container.performed, container.rect) else {
            return false;
        };
        if !self.is_simple_container(parent, styles) {
            return false;
        }
        let size_input = match self.get(parent).measured {
            Queries::None => None,
            Queries::One(input) => Some(input),
            Queries::Many => return false,
        };
        let cache = &mut self.get_mut(parent).cache;
        let old_size = match size_input {
            Some(input) => match cache.get(&input) {
                Some(old) => Some((input, old.size)),
                None => return false,
            },
            None => None,
        };
        let Some(old) = cache.get(&input) else {
            return false;
        };
        self.get_mut(parent).invalidate();
        for &(_, id) in changed {
            self.get_mut(id).invalidate();
        }
        let (same_size, new) = self.run_layout(styles, work, |tree| {
            let mut compute = |input: LayoutInput| tree.compute_child_layout(parent.into(), input);
            let same_size = old_size.is_none_or(|(input, size)| compute(input).size == size);
            (same_size, compute(input))
        });
        let overflow = new.scrollable_overflow_rect;
        if !same_size || as_read(new) != as_read(old) {
            return false;
        }
        self.get_mut(parent).layout.scrollable_overflow_rect = overflow;
        self.place_children(parent, rect);
        true
    }

    /// Whether the box `id` is a container whose layout depends on nothing but
    /// its inputs and its children: a flex container in a block or a block in
    /// a flex container, in flow, with only leaves in flow as children, and
    /// without scrollbars in it or around it.
    fn is_simple_container(&self, id: BoxId, styles: &Styles) -> bool {
        let container = self.get(id);
        let Some(outer) = container.parent else {
            return false;
        };
        if container.out_of_flow
            || !matches!(
                (container.kind, self.get(outer).kind),
                (BoxKind::Block, BoxKind::Flex) | (BoxKind::Flex, BoxKind::Block)
            )
        {
            return false;
        }
        let has_scrollbar_or_is_atomic = |id: BoxId| {
            let ancestor = self.get(id);
            ancestor.bars != [false; 2] || ancestor.kind == BoxKind::Atomic
        };
        if self
            .self_and_ancestors(outer)
            .any(has_scrollbar_or_is_atomic)
        {
            return false;
        }
        let is_simple_leaf = |&id: &BoxId| {
            let child = self.get(id);
            let style = child.node.and_then(|node| styles.of(node));
            !child.out_of_flow
                && child.children.is_empty()
                && child.bars == [false; 2]
                && !style.is_some_and(|style| scrolls(style, child.kind))
        };
        if !container.children.iter().all(is_simple_leaf) {
            return false;
        }
        let style = style_of(styles, container.node);
        style.rare.control.is_none() && !scrolls(style, container.kind)
    }

    /// Places the children of the box `parent`, which are leaves, in its
    /// border box `rect`.
    fn place_children(&mut self, parent: BoxId, rect: Rect) {
        for index in 0..self.get(parent).children.len() {
            let child = self.get(parent).children[index];
            let child = self.get_mut(child);
            child.rect = Some(Rect {
                x: rect.x + child.layout.location.x,
                y: rect.y + child.layout.location.y,
                width: child.layout.size.width,
                height: child.layout.size.height,
            });
        }
    }

    /// Lays out the inline root `id`, whose text changed.
    ///
    /// If nothing around it reads more of it than its size and overflow, it is
    /// laid out alone. The document is then laid out only if those changed.
    fn relayout_reshaped(&mut self, id: BoxId, styles: &Styles, work: &mut LayoutWork) {
        let field_line = self.is_field_line(id, styles);
        let alone = field_line || self.is_alone_in_blocks(id);
        let input = self.get(id).performed;
        let old = input.and_then(|input| self.get_mut(id).cache.get(&input));
        let dirty = self.layout_dirty;
        self.invalidate(id);
        let (Some(input), Some(old), true) = (input, old, alone) else {
            return;
        };
        self.layout_dirty = dirty;
        let new = self.run_layout(styles, work, |tree| {
            tree.compute_child_layout(id.into(), input)
        });
        // The parent keeps what it took from the old overflow: it reads that
        // only where it goes past the border box.
        self.get_mut(id).layout.scrollable_overflow_rect = new.scrollable_overflow_rect;
        self.layout_dirty |= if field_line {
            new.size != old.size
        } else {
            as_read(new) != as_read(old)
        };
    }

    /// Whether the inline root `id` is the line of a single-line text field.
    /// Such a line is clipped, so only its size matters to the field.
    fn is_field_line(&self, id: BoxId, styles: &Styles) -> bool {
        let root = self.get(id);
        let is_field = |id: BoxId| {
            self.get(id)
                .node
                .and_then(|node| styles.of(node))
                .and_then(|style| style.rare.control.as_ref())
                .is_some_and(|look| look.kind.is_single_line())
        };
        root.children.is_empty()
            && root.hoisted.is_empty()
            && root.node.is_none()
            && root.parent.is_some_and(is_field)
    }

    /// Whether the inline root `id` holds no boxes and is in flow in block
    /// containers up to the root.
    fn is_alone_in_blocks(&self, id: BoxId) -> bool {
        let root = self.get(id);
        root.children.is_empty()
            && root.hoisted.is_empty()
            && root.parent.is_some()
            && self.self_and_ancestors(id).all(|id| {
                let layout_box = self.get(id);
                let parent = layout_box.parent;
                !layout_box.out_of_flow
                    && parent.is_none_or(|parent| self.get(parent).kind == BoxKind::Block)
            })
    }

    /// Replaces a long list of changes by "everything changed".
    ///
    /// It grows when layouts follow each other without painting. Past this
    /// size, painting all is less work than painting the changes.
    pub(super) fn bound_changes(&mut self) {
        let changed = &mut self.changed;
        if changed.roots.len() + changed.boxes.len() > 2 * self.boxes.len() + 16 {
            *changed = LayoutChanges {
                all: true,
                ..Default::default()
            };
        }
    }
}

/// `output` as a block container reads it of a child: the overflow counts only
/// where it goes past the border box.
fn as_read(mut output: taffy::LayoutOutput) -> taffy::LayoutOutput {
    let size = output.size;
    let overflow = &mut output.scrollable_overflow_rect;
    overflow.left = overflow.left.min(0.0);
    overflow.top = overflow.top.min(0.0);
    overflow.right = overflow.right.max(size.width);
    overflow.bottom = overflow.bottom.max(size.height);
    output
}
