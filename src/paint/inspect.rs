//! What a debug inspector shows about an element: its boxes, and a highlight
//! over them.

use super::{
    Item, Kept, KeptScene, Radii, Step, Transform,
    geometry::{Sides, inset, intersection, moved, scaled},
    line_box::line_boxes,
};
use crate::{
    BoxFragment, BoxModel, Owner, Rect,
    layout::{BoxId, BoxTree, borders},
    limits::MAX_PAINT_ITEMS,
    style::ComputedStyle,
};

/// The highlight colors of the content, padding, border and margin of a box.
const CONTENT_COLOR: [u8; 4] = [111, 168, 220, 168];
const PADDING_COLOR: [u8; 4] = [147, 196, 125, 140];
const BORDER_COLOR: [u8; 4] = [255, 229, 153, 168];
const MARGIN_COLOR: [u8; 4] = [246, 178, 107, 168];

/// The boxes of an element, and the space that they are painted in.
pub(crate) struct Inspection {
    pub(crate) model: BoxModel,
    /// The space, as the index of its transform.
    space: Option<u32>,
    /// How far things in the space are from where layout placed them, in CSS
    /// px.
    shift: (f32, f32),
}

/// Looks up the boxes of `owner` in the layout `boxes` and in `scene`, which was
/// painted from it at `scale`. `None` if it has none, or if its transform leaves
/// no area.
pub(crate) fn inspect(
    scene: &KeptScene,
    boxes: &BoxTree,
    owner: Owner,
    scale: f32,
) -> Option<Inspection> {
    let style = scene.styles.of(owner)?;
    let (id, fragments, space) = match boxes.box_of(owner) {
        Some(id) => (id, vec![box_fragment(boxes, id, style)?], scene.space(id)),
        None => {
            let fragments = inline_fragments(boxes, owner, style)?;
            let root = *boxes.inline_roots(owner).first()?;
            (root, fragments, scene.step_space(Step::Text(root, 0)))
        }
    };
    let laid_out = boxes.get(id).rect?;
    let painted = scene.rect(id)?;
    let shift = (painted.x - laid_out.x, painted.y - laid_out.y);
    let mut to_viewport = match space {
        None => Transform::IDENTITY,
        Some(space) => scene.spaces().get(space as usize)?.absolute?,
    };
    // The transform maps pixels, but the model is in CSS px. Things in the space
    // are shifted before the transform applies.
    to_viewport.0[4] /= scale;
    to_viewport.0[5] /= scale;
    (to_viewport.0[4], to_viewport.0[5]) = to_viewport.apply(shift);
    Some(Inspection {
        model: BoxModel {
            fragments,
            to_viewport,
        },
        space,
        shift,
    })
}

/// The areas of the box `id` of `style`.
fn box_fragment(boxes: &BoxTree, id: BoxId, style: &ComputedStyle) -> Option<BoxFragment> {
    let layout_box = boxes.get(id);
    let layout = &layout_box.layout;
    let margins = if layout_box.placed_input.is_some() {
        boxes.inline_margins(id, style)
    } else {
        sides(layout.margin)
    };
    Some(fragment(
        layout_box.rect?,
        sides(layout.border),
        sides(layout.padding),
        margins,
    ))
}

/// The areas of the inline element `owner` of `style` on each line, and of the
/// blocks that split it. `None` if there are none.
fn inline_fragments(
    boxes: &BoxTree,
    owner: Owner,
    style: &ComputedStyle,
) -> Option<Vec<BoxFragment>> {
    let mut fragments = Vec::new();
    let borders = sides(borders(style));
    for &root in boxes.inline_roots(owner) {
        let inline = boxes.inline(root)?;
        let Some(first) = inline.fragments_of(owner).next() else {
            continue;
        };
        let paddings = inline.paddings(style);
        let margins = boxes.inline_margins(root, style);
        for line in line_boxes(inline, first.run, boxes.get(root).rect?) {
            let edges = line.edges.sides();
            // Where a line cuts the element, it has none of the three.
            let own = |widths: Sides<f32>| -> Sides<f32> {
                std::array::from_fn(|side| if edges[side] { widths[side] } else { 0.0 })
            };
            fragments.push(fragment(
                line.rect,
                own(borders),
                own(paddings),
                own(margins),
            ));
        }
    }
    if owner.pseudo().is_none()
        && let Some(area) = boxes.split_area(owner.node())
    {
        fragments.push(fragment(area, [0.0; 4], [0.0; 4], [0.0; 4]));
    }
    (!fragments.is_empty()).then_some(fragments)
}

/// The areas of a box with the border box `border`.
fn fragment(
    border: Rect,
    borders: Sides<f32>,
    paddings: Sides<f32>,
    margins: Sides<f32>,
) -> BoxFragment {
    let padding = inset(border, borders);
    BoxFragment {
        content: inset(padding, paddings),
        padding,
        border,
        margin: inset(border, margins.map(|margin| -margin)),
    }
}

fn sides(rect: taffy::Rect<f32>) -> Sides<f32> {
    [rect.top, rect.right, rect.bottom, rect.left]
}

impl Inspection {
    /// The items that highlight the boxes of `node` at `scale`, one color for
    /// each area. There are only as many as still fit in the list of `kept`.
    pub(crate) fn highlight(&self, node: Owner, scale: f32, kept: &Kept) -> Vec<Item> {
        let mut items = Vec::new();
        let mut fill = |rect: Rect, color| {
            let is_full = kept.weight + items.len() >= MAX_PAINT_ITEMS;
            if rect.width <= 0.0 || rect.height <= 0.0 || is_full {
                return;
            }
            items.push(Item::Fill {
                node,
                rect: scaled(moved(rect, self.shift), scale),
                radii: Radii::default(),
                color,
                clip: None,
                transform: self.space,
            });
        };
        for fragment in &self.model.fragments {
            let &BoxFragment {
                content,
                padding,
                border,
                margin,
            } = fragment;
            fill(content, CONTENT_COLOR);
            for (outer, inner, color) in [
                (padding, content, PADDING_COLOR),
                (border, padding, BORDER_COLOR),
                (margin, border, MARGIN_COLOR),
            ] {
                if outer != inner {
                    for band in bands_around(outer, inner) {
                        fill(band, color);
                    }
                }
            }
        }
        items
    }
}

/// What of `outer` is outside of `inner`: the parts above, below, left and right
/// of it. Parts can be empty, with a size of 0 or less.
fn bands_around(outer: Rect, inner: Rect) -> [Rect; 4] {
    let hole = intersection(outer, inner);
    let right = hole.x + hole.width;
    let bottom = hole.y + hole.height;
    [
        Rect {
            height: hole.y - outer.y,
            ..outer
        },
        Rect {
            y: bottom,
            height: outer.y + outer.height - bottom,
            ..outer
        },
        Rect {
            x: outer.x,
            width: hole.x - outer.x,
            ..hole
        },
        Rect {
            x: right,
            width: outer.x + outer.width - right,
            ..hole
        },
    ]
}
