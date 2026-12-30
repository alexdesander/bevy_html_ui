//! Placing: turns the layouts of the boxes, which are relative to each other,
//! into rectangles in document coordinates.
//!
//! taffy places a box relative to its parent, or to its containing block if it
//! is out of flow. Chromium moves some boxes beyond that, which happens here:
//!
//! - The root moves by its `auto` margins ([`RootShift`]).
//! - The line of a text field or select is centered ([`CenteredLine`]).
//! - A block inside inline elements moves with those that are relatively
//!   positioned ([`Splits`]).

use std::collections::HashMap;

use super::{
    BoxId, BoxTree, Rect, SplitElement,
    style::{relative_offset, root_margin_shift},
};
use crate::{
    ControlKind,
    css::values::{LengthPercentageAuto, Position},
    style::{ComputedStyle, Styles},
};

/// The space Chromium leaves at the start of the line of a select, in CSS px.
const SELECT_INNER_PADDING: f32 = 4.0;

impl BoxTree {
    /// Sets the document rectangle of every box, and the size of the content.
    ///
    /// `root` is the root box, and `width` the width it was laid out in.
    pub(super) fn place(&mut self, root: BoxId, styles: &Styles, width: f32) {
        let root_shift = RootShift::new(self, root, styles, width);
        let mut splits = Splits::take(self, styles);
        let mut stack = vec![(root, root_shift.shift, 0.0)];
        while let Some((id, origin_x, origin_y)) = stack.pop() {
            let Rect { x, y, .. } = self.set_rect(id, origin_x, origin_y);
            let layout = self.get(id).layout;
            let content_width = layout.content_box_width();
            let centered = self.centered_line(id, styles);
            for index in 0..self.get(id).children.len() {
                let child = self.get(id).children[index];
                if self.get(child).out_of_flow {
                    continue;
                }
                let (mut child_x, mut child_y) = (x, y);
                if let Some(centered) = &centered
                    && self.get(child).node.is_none()
                {
                    let line_height = self.get(child).layout.size.height;
                    let (right, down) = centered.offset(layout.content_box_height(), line_height);
                    child_x += right;
                    child_y += down;
                }
                for style in splits.relative_around(child) {
                    let (right, down) = relative_offset(style, content_width, None);
                    child_x += right;
                    child_y += down;
                }
                if splits.split_in.contains_key(&child) {
                    let left = child_x + layout.border.left + layout.padding.left;
                    splits.anonymous.insert(child, (left, content_width));
                }
                stack.push((child, child_x, child_y));
            }
            for index in 0..self.get(id).hoisted.len() {
                let hoisted = self.get(id).hoisted[index];
                let stays = id == root && root_shift.leaves(self, hoisted, styles);
                stack.push((hoisted, if stays { x - root_shift.shift } else { x }, y));
            }
        }
        self.set_split_areas(splits);
        self.cover_content(root, &root_shift, styles);
    }

    /// Sets the rectangle of the box `id`, which is relative to the box at
    /// `(origin_x, origin_y)`, and notes the box if it moved.
    pub(super) fn set_rect(&mut self, id: BoxId, origin_x: f32, origin_y: f32) -> Rect {
        let layout_box = self.get_mut(id);
        let layout = &layout_box.layout;
        let rect = Rect {
            x: origin_x + layout.location.x,
            y: origin_y + layout.location.y,
            width: layout.size.width,
            height: layout.size.height,
        };
        if layout_box.rect.replace(rect) != Some(rect) {
            self.changed.boxes.push(id);
        }
        rect
    }

    /// How the box `id` centers its line, if it is a control that does.
    fn centered_line(&self, id: BoxId, styles: &Styles) -> Option<CenteredLine> {
        let node = self.get(id).node.filter(|node| node.pseudo().is_none())?;
        let style = styles.of(node)?;
        let look = style.rare.control.as_ref()?;
        if look.kind == ControlKind::Select && style.rare.appearance.is_auto() {
            Some(CenteredLine::Select)
        } else {
            look.kind.is_single_line().then_some(CenteredLine::Field)
        }
    }

    /// Sets the area of each element that blocks split: the smallest rectangle
    /// around the anonymous blocks around those blocks. Gives the lists of
    /// `splits` back to the tree.
    fn set_split_areas(&mut self, splits: Splits<'_>) {
        // By element, from the blocks directly in it. The minimum and maximum
        // of edges are exact, so the result does not depend on the order of
        // the hash map.
        let mut areas: Vec<Option<Edges>> = vec![None; splits.chain.len()];
        for (&block, &index) in &splits.split_in {
            if !self.get(block).out_of_flow
                && let Some(area) = areas.get_mut(index as usize)
                && let Some(mut rect) = self.get(block).rect
            {
                // The anonymous block is as wide as the content box of the
                // container.
                if let Some(&(x, width)) = splits.anonymous.get(&block) {
                    (rect.x, rect.width) = (x, width);
                }
                Edges::extend(area, Edges::of(rect));
            }
        }
        // Inner elements come after the ones around them, so going backward
        // adds each area to the element around it once it is complete.
        self.split_areas.clear();
        for (index, &SplitElement { element, parent }) in splits.chain.iter().enumerate().rev() {
            let Some(area) = areas[index] else {
                continue;
            };
            self.split_areas.insert(element, area.rect());
            if let Some(outer) = parent.and_then(|parent| areas.get_mut(parent as usize)) {
                Edges::extend(outer, area);
            }
        }
        self.split_chain = splits.chain;
        self.split_in = splits.split_in;
    }

    /// Extends the content size over the root's box, its overflow, and the
    /// absolutely positioned boxes placed against the viewport. Fixed boxes do
    /// not scroll, so they extend nothing.
    fn cover_content(&mut self, root: BoxId, root_shift: &RootShift, styles: &Styles) {
        let root_box = self.get(root);
        let overflow = root_box.rect.map(|rect| {
            let area = root_box.layout.scrollable_overflow_rect;
            let border = root_box.layout.border;
            Rect {
                x: rect.x + border.left,
                y: rect.y + border.top,
                width: area.right,
                height: area.bottom,
            }
        });
        let hoisted = root_box
            .hoisted
            .iter()
            .filter(|&&id| root_shift.transformed || !self.is_fixed(id, styles))
            .map(|&id| self.get(id).rect);
        let (mut width, mut height) = self.content_size;
        for rect in [root_box.rect, overflow]
            .into_iter()
            .chain(hoisted)
            .flatten()
        {
            width = width.max(rect.x + rect.width);
            height = height.max(rect.y + rect.height);
        }
        self.content_size = (width, height);
    }

    fn is_fixed(&self, id: BoxId, styles: &Styles) -> bool {
        self.style_of_box(id, styles)
            .is_some_and(|style| style.position == Position::Fixed)
    }

    /// The style of the element of the box `id`. `None` for an anonymous box.
    fn style_of_box<'s>(&self, id: BoxId, styles: &'s Styles) -> Option<&'s ComputedStyle> {
        styles.of(self.get(id).node?)
    }
}

/// How far the root moves by its `auto` margins, which taffy leaves at 0.
struct RootShift {
    shift: f32,
    /// Whether the root is transformed. It is then the containing block of
    /// all out-of-flow boxes in it.
    transformed: bool,
    /// Whether the root is relatively positioned. It is then the containing
    /// block of the absolutely positioned boxes in it, but not of fixed ones.
    relative: bool,
}

impl RootShift {
    fn new(boxes: &BoxTree, root: BoxId, styles: &Styles, width: f32) -> RootShift {
        let Some(style) = boxes.style_of_box(root, styles) else {
            return RootShift {
                shift: 0.0,
                transformed: false,
                relative: false,
            };
        };
        let in_flow = matches!(style.position, Position::Static | Position::Relative);
        RootShift {
            shift: if in_flow {
                root_margin_shift(style, width, boxes.get(root).layout.size.width)
            } else {
                0.0
            },
            transformed: style.is_transformed(),
            relative: style.position == Position::Relative,
        }
    }

    /// Whether the box `id`, which is hoisted to the root, stays where it is
    /// when the root moves: the viewport is its containing block, not the
    /// root.
    ///
    /// Such a box with `left` and `right` both `auto` moves all the same. It
    /// sits at its static position, which taffy gives relative to the root.
    fn leaves(&self, boxes: &BoxTree, id: BoxId, styles: &Styles) -> bool {
        self.shift != 0.0
            && !self.transformed
            && (!self.relative || boxes.is_fixed(id, styles))
            && boxes.style_of_box(id, styles).is_some_and(|style| {
                style.left != LengthPercentageAuto::Auto
                    || style.right != LengthPercentageAuto::Auto
            })
    }
}

/// A control that centers its line in its content box, as in Chromium.
enum CenteredLine {
    /// A single-line text field.
    Field,
    /// A select with `appearance: auto`.
    Select,
}

impl CenteredLine {
    /// How far the line moves right and down.
    ///
    /// Chromium also centers a line that is taller than its field, but starts
    /// one that is taller than its select at the top.
    fn offset(&self, content_height: f32, line_height: f32) -> (f32, f32) {
        let down = (content_height - line_height) / 2.0;
        match self {
            CenteredLine::Field => (0.0, down),
            CenteredLine::Select => (SELECT_INNER_PADDING, down.max(0.0)),
        }
    }
}

/// The inline elements that blocks split, while the boxes are placed.
struct Splits<'s> {
    /// Taken from [`BoxTree::split_chain`].
    chain: Vec<SplitElement>,
    /// Taken from [`BoxTree::split_in`].
    split_in: HashMap<BoxId, u32>,
    /// For each of `chain`, the nearest relatively positioned one among it and
    /// the ones around it, by its index, with its style.
    relative: Vec<Option<(u32, &'s ComputedStyle)>>,
    /// For each block that splits an element, the left edge and the width of
    /// the anonymous block around it.
    anonymous: HashMap<BoxId, (f32, f32)>,
}

impl<'s> Splits<'s> {
    fn take(boxes: &mut BoxTree, styles: &'s Styles) -> Splits<'s> {
        let chain = std::mem::take(&mut boxes.split_chain);
        let mut relative: Vec<Option<(u32, &ComputedStyle)>> = Vec::with_capacity(chain.len());
        for (index, &SplitElement { element, parent }) in chain.iter().enumerate() {
            let own = styles
                .of(element)
                .filter(|style| style.position == Position::Relative)
                .map(|style| (index as u32, style));
            let outer = parent.and_then(|parent| relative.get(parent as usize).copied().flatten());
            relative.push(own.or(outer));
        }
        Splits {
            chain,
            split_in: std::mem::take(&mut boxes.split_in),
            relative,
            anonymous: HashMap::new(),
        }
    }

    /// The styles of the relatively positioned elements that the block `block`
    /// splits, innermost first.
    fn relative_around(&self, block: BoxId) -> impl Iterator<Item = &'s ComputedStyle> {
        let nearest = |index: u32| self.relative.get(index as usize).copied().flatten();
        let mut next = self.split_in.get(&block).and_then(|&index| nearest(index));
        std::iter::from_fn(move || {
            let (index, style) = next?;
            next = self.chain.get(index as usize)?.parent.and_then(nearest);
            Some(style)
        })
    }
}

/// A rectangle by its edges.
#[derive(Clone, Copy)]
struct Edges {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Edges {
    fn of(rect: Rect) -> Edges {
        Edges {
            left: rect.x,
            top: rect.y,
            right: rect.x + rect.width,
            bottom: rect.y + rect.height,
        }
    }

    fn rect(self) -> Rect {
        Rect {
            x: self.left,
            y: self.top,
            width: self.right - self.left,
            height: self.bottom - self.top,
        }
    }

    /// Extends `area` to hold `with`.
    fn extend(area: &mut Option<Edges>, with: Edges) {
        *area = Some(area.map_or(with, |area| Edges {
            left: area.left.min(with.left),
            top: area.top.min(with.top),
            right: area.right.max(with.right),
            bottom: area.bottom.max(with.bottom),
        }));
    }
}
