//! Paints the backgrounds and borders of inline elements, line by line.

use std::collections::HashMap;

use super::{Builder, Target, images::is_plain};
use crate::{
    Owner, Rect,
    layout::BoxId,
    paint::{
        Radii,
        geometry::snap,
        line_box::{LineBox, line_boxes},
        painted_box::{PaintedBox, PaintedKind, border_widths},
    },
};

/// The boxes of an inline element on all its lines, put side by side in one
/// row. Background images go on from one box in the row to the next.
pub(super) struct Row {
    /// How wide all boxes are together, in CSS px.
    width: f32,
    /// How wide the boxes before those of an inline root are together, in CSS
    /// px. An element is in several inline roots if a block splits it.
    before: HashMap<BoxId, f32>,
}

impl Row {
    /// How far the boxes in the inline root `root` are along the row, and how
    /// wide the row is.
    fn place_of(&self, root: BoxId) -> (f32, f32) {
        let before = self.before.get(&root).copied().unwrap_or(0.0);
        (before, self.width)
    }
}

impl Builder<'_> {
    /// Paints the inline elements `spans` of the inline root `root`, each on
    /// all its lines. The start edge is on the first line, and the end edge on
    /// the last.
    pub(super) fn inline_elements(&mut self, root: BoxId, spans: impl IntoIterator<Item = u32>) {
        let Some((inline, origin)) = self.scene.inline(root) else {
            return;
        };
        let clip = self.scene.parts.content_clip(root);
        for span in spans {
            let Some(run) = inline.run(span) else {
                continue;
            };
            let Some(style) = self.scene.visible_style(run.node) else {
                continue;
            };
            let has_images = !is_plain(style) || style.rare.border_image_source.is_some();
            let ((mut before, width), paddings) = if has_images {
                let paddings = inline.paddings(style).map(|padding| padding * self.scale);
                (self.place_in_row(run.node, root), paddings)
            } else {
                Default::default()
            };
            let borders = border_widths(style, self.scale);
            let has_border_image = self.has_border_image(style);
            for LineBox { rect, edges } in line_boxes(inline, span, origin) {
                let row = Rect {
                    x: rect.x - before,
                    width,
                    ..rect
                };
                before += rect.width;
                let bounds = snap(rect, self.scale);
                let corners = edges.rounded_corners();
                let painted = PaintedBox {
                    kind: PaintedKind::Line,
                    whole: row,
                    rect,
                    bounds,
                    radii: Radii::of_box(style, bounds, self.scale, corners),
                    edges: edges.sides(),
                    origin: row,
                    borders,
                    paddings,
                    has_border_image,
                    scale: self.scale,
                };
                let target = Target {
                    node: run.node,
                    clip,
                };
                self.decorations(target, style, &painted);
            }
        }
    }

    /// How far the boxes of the inline element `node` in the inline root `root`
    /// are along the [`Row`] of all its boxes, and how wide that row is, both
    /// in CSS px.
    fn place_in_row(&mut self, node: Owner, root: BoxId) -> (f32, f32) {
        if let Some(row) = self.rows.get(&node) {
            return row.place_of(root);
        }
        let row = self.new_row(node);
        let place = row.place_of(root);
        self.rows.insert(node, row);
        place
    }

    /// Measures the boxes of the inline element `node`.
    fn new_row(&mut self, node: Owner) -> Row {
        let boxes = self.scene.boxes;
        let roots = boxes.inline_roots(node);
        let mut row = Row {
            width: 0.0,
            before: roots.iter().map(|&root| (root, 0.0)).collect(),
        };
        let container = roots.first().and_then(|&root| boxes.get(root).parent);
        // A block that splits the element is as wide as the container, and its
        // width counts.
        let (siblings, block_width) = match container {
            Some(container) if roots.len() > 1 => {
                let container = boxes.get(container);
                let places = &mut self.sibling_places;
                if !places.contains_key(&roots[0]) {
                    places.extend(container.children.iter().copied().zip(0..));
                }
                let places = || roots.iter().filter_map(|root| places.get(root).copied());
                let first = places().min().unwrap_or(0);
                let end = places().max().map_or(0, |last| last + 1);
                (
                    &container.children[first..end],
                    container.layout.content_box_width(),
                )
            }
            _ => (roots, 0.0),
        };
        for &sibling in siblings {
            if let Some(before) = row.before.get_mut(&sibling) {
                *before = row.width;
                let fragments = boxes
                    .inline(sibling)
                    .into_iter()
                    .flat_map(|inline| inline.fragments_of(node));
                row.width += fragments.map(|fragment| fragment.rect.width).sum::<f32>();
            } else if row.width > 0.0 && !boxes.get(sibling).out_of_flow {
                row.width += block_width;
            }
        }
        row
    }
}
