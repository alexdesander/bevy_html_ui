//! Finds the space and the clip of each box.

use super::{
    Scene,
    clips::{SceneClip, padding_clip, padding_radii, picker_hit_area},
};
use crate::{
    ControlKind, Owner,
    css::{
        PseudoElement,
        values::{Overflow, Position},
    },
    layout::{BoxId, BoxKind, bars, scrolls, viewport_element},
    paint::{Radii, geometry::snap},
    style::ComputedStyle,
};

/// What the walk over the boxes needs to know besides the scene.
struct Walk<'w> {
    /// The containing block of each out-of-flow box, by index.
    containers: &'w [Option<BoxId>],
    /// The element whose `overflow` applies to the viewport. Its own box does
    /// not clip.
    viewport: Option<Owner>,
    /// The same element, if the viewport scrolls. Its own box does not scroll.
    scrolled_viewport: Option<Owner>,
    scale: f32,
}

impl Scene<'_> {
    /// Finds the space and the clip of the boxes `roots` and all boxes in
    /// them, and adds the spaces and clips that they make.
    ///
    /// Both come from the containing block of a box, which is in `containers`
    /// for an out-of-flow box and is the parent for others:
    ///
    /// - A box is in the space of its containing block's content. A transformed
    ///   box makes a space of its own there. The content of a scroll container
    ///   is in one more space inside that of its box.
    /// - A box is clipped like its containing block's content. If its
    ///   `overflow` clips, its content is also clipped to its padding box.
    pub(super) fn place_boxes(
        &mut self,
        roots: Vec<BoxId>,
        containers: &[Option<BoxId>],
        scale: f32,
    ) {
        let walk = Walk {
            containers,
            viewport: viewport_element(self.dom, self.styles).map(|(node, _)| Owner::from(node)),
            scrolled_viewport: self.boxes.viewport.map(|(node, _)| Owner::from(node)),
            scale,
        };
        // In tree order, so that a containing block comes before the boxes it
        // contains. The order of the ids would not do: they depend on when
        // each box was made.
        let mut stack = roots;
        stack.reverse();
        while let Some(id) = stack.pop() {
            stack.extend(self.boxes.get(id).children.iter().rev());
            self.place_box(id, &walk);
        }
        self.parts
            .scrollbars
            .sort_unstable_by_key(|(id, _)| id.index());
    }

    fn place_box(&mut self, id: BoxId, walk: &Walk) {
        let index = id.index();
        let layout_box = self.boxes.get(id);
        let container = if layout_box.out_of_flow {
            walk.containers[index]
        } else {
            layout_box.parent
        };

        self.parts.places[index].space = self.outer_space(id, container, walk.scale);
        if let Some(space) = self.add_transform_space(id, walk.scale) {
            self.parts.places[index].space = Some(space);
        }
        let space = self.parts.places[index].space;

        let scroller = self.scroller(id, walk);
        self.parts.places[index].content_space = match scroller {
            Some(node) => Some(self.add_scroll_space(space, node.node(), walk.scale)),
            None => space,
        };
        if let Some(node) = scroller
            && matches!(node.pseudo(), None | Some(PseudoElement::Picker))
            && let Some(bars) = bars(self.boxes, self.styles, node.node())
        {
            let bars = self.add_bars(space, node.node(), bars, walk.scale);
            self.parts.scrollbars.push((id, bars));
        }

        let around = container.and_then(|container| self.parts.content_clip(container));
        self.parts.places[index].clip = around;
        self.parts.places[index].content_clip =
            match self.own_clip(id, around, scroller.is_some(), walk) {
                Some(clip) => {
                    let clip = clip.merged(&self.parts.clips, walk.scale);
                    self.parts.clips.push(clip);
                    Some(self.parts.clips.len() as u32 - 1)
                }
                None => around,
            };
    }

    /// The space that the box `id` is placed in: that of the content of its
    /// containing block `container`.
    fn outer_space(&mut self, id: BoxId, container: Option<BoxId>, scale: f32) -> Option<u32> {
        let Some(container) = container else {
            // The root scrolls with the viewport. A picker does not.
            return match (self.boxes.viewport, self.dom.document_element()) {
                (Some(_), Some(html)) if !self.boxes.is_top_layer(id) => {
                    Some(self.add_scroll_space(None, html, scale))
                }
                _ => None,
            };
        };
        if self.is_fixed_to_viewport(id, container) {
            return None;
        }
        self.parts.place(container).content_space
    }

    /// Whether the box `id`, whose containing block is `container`, is fixed
    /// and does not scroll with the viewport. A transformed root element is the
    /// containing block of its fixed descendants, so they scroll with it.
    fn is_fixed_to_viewport(&self, id: BoxId, container: BoxId) -> bool {
        Some(container) == self.boxes.root()
            && self
                .style(container)
                .is_some_and(|root| !root.is_transformed())
            && self
                .style(id)
                .is_some_and(|style| style.position == Position::Fixed)
    }

    /// The element of the box `id` if its content scrolls in the box: that of
    /// a scroll container, or a text field.
    fn scroller(&self, id: BoxId, walk: &Walk) -> Option<Owner> {
        let layout_box = self.boxes.get(id);
        layout_box.node.filter(|&node| {
            Some(node) != walk.scrolled_viewport
                && self.styles.of(node).is_some_and(|style| {
                    scrolls(style, layout_box.kind)
                        || control_kind(node, style).is_some_and(ControlKind::is_text)
                })
        })
    }

    /// The clip that the box `id` makes for its content, inside the clip
    /// `parent`, if its `overflow` clips.
    fn own_clip(
        &self,
        id: BoxId,
        parent: Option<u32>,
        is_scroller: bool,
        walk: &Walk,
    ) -> Option<SceneClip> {
        let layout_box = self.boxes.get(id);
        let node = layout_box.node?;
        if Some(node) == walk.viewport || layout_box.kind == BoxKind::Replaced {
            return None;
        }
        let style = self.styles.of(node)?;
        let border_box = self.rect(id)?;
        let mut rect = padding_clip(style, border_box)?;
        // Recorded from Chromium: a single-line text field clips at the sides
        // of its content box.
        if control_kind(node, style).is_some_and(ControlKind::is_single_line) {
            let padding = layout_box.layout.padding;
            rect.x += padding.left;
            rect.width = (rect.width - padding.left - padding.right).max(0.0);
        }
        let bars = layout_box.layout.scrollbar_size;
        if is_scroller {
            // Content does not show under the scrollbars.
            rect.width = (rect.width - bars.width).max(0.0);
            rect.height = (rect.height - bars.height).max(0.0);
        }

        // A clip of one axis alone has straight edges.
        let clips_both =
            style.overflow_x != Overflow::Visible && style.overflow_y != Overflow::Visible;
        let radii = |border_box, inner, scale| {
            if clips_both {
                padding_radii(style, border_box, inner, scale)
            } else {
                Radii::default()
            }
        };
        let css_radii = radii(border_box, rect, 1.0);
        let is_picker = node.pseudo() == Some(PseudoElement::Picker);
        let scale = walk.scale;
        Some(SceneClip {
            rect,
            radii: css_radii,
            pixel_radii: radii(snap(border_box, scale), snap(rect, scale), scale),
            space: self.parts.place(id).space,
            parent,
            hit: if is_picker && css_radii.is_zero() {
                picker_hit_area(border_box, rect, bars)
            } else {
                rect
            },
        })
    }
}

/// Which form control `node` of `style` is, if any. A pseudo-element of a
/// control is none.
fn control_kind(node: Owner, style: &ComputedStyle) -> Option<ControlKind> {
    let look = style.rare.control.as_ref()?;
    node.pseudo().is_none().then_some(look.kind)
}
