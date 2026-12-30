//! Where the boxes of elements and texts are.

use super::Document;
use crate::{
    NodeId, NodeKind, Owner, Rect,
    css::PseudoElement,
    paint::{self, KeptScene, Transform},
};

/// The boxes of one element, before scrolling and transforms.
#[derive(Clone, PartialEq, Debug)]
pub struct BoxModel {
    /// The boxes. An inline element has one per line it is on, in the order of
    /// the lines.
    pub fragments: Vec<BoxFragment>,
    /// Maps layout coordinates to viewport coordinates, both in CSS px.
    pub to_viewport: Transform,
}

/// One box, in CSS px from the document's origin.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BoxFragment {
    /// The content box.
    pub content: Rect,
    /// The content box with its padding.
    pub padding: Rect,
    /// The padding box with its border.
    pub border: Rect,
    /// The border box with its margins.
    pub margin: Rect,
}

/// The element `node`, or its pseudo-element `pseudo`.
pub(super) fn owner_of(node: NodeId, pseudo: Option<PseudoElement>) -> Owner {
    match pseudo {
        Some(pseudo) => Owner::pseudo_of(node, pseudo),
        None => node.into(),
    }
}

impl Document {
    /// The border box of the element `node` in CSS px from the document's
    /// origin, not rounded, as of the last
    /// [`update_layout`](Self::update_layout). `None` if it has no box.
    ///
    /// For an inline element this is what `getBoundingClientRect` gives: the
    /// smallest rectangle around its boxes on each line. If blocks split the
    /// element, the anonymous blocks around them count too. Each of these is
    /// as wide as the content box of its container.
    pub fn border_box(&self, node: NodeId) -> Option<Rect> {
        if !self.dom.owns(node) {
            return None;
        }
        if let Some(id) = self.boxes.box_of(node) {
            return self.boxes.get(id).rect;
        }
        self.fragments(node)
            .chain(self.boxes.split_area(node))
            .reduce(Rect::union)
    }

    /// The boxes of an element or pseudo-element, and how they map to the
    /// viewport.
    ///
    /// `None` if it has no box, or if its transform or one around it leaves it
    /// without an area.
    pub fn box_model(&self, node: NodeId, pseudo: Option<PseudoElement>) -> Option<BoxModel> {
        self.dom.tag(node)?;
        let owner = owner_of(node, pseudo);
        self.with_scene(|scene, scale| {
            Some(paint::inspect(scene, &self.boxes, owner, scale)?.model)
        })
    }

    /// The boxes of the text node `node`, one per line it is on, in CSS px
    /// from the document's origin, as of the last
    /// [`update_layout`](Self::update_layout).
    ///
    /// Each is as wide as the text on that line, without white space that hangs
    /// at the end of the line, and as tall as the ascent and descent of the
    /// font.
    pub fn text_fragments(&self, node: NodeId) -> Vec<Rect> {
        if !matches!(self.dom.kind(node), Some(NodeKind::Text(_))) {
            return Vec::new();
        }
        self.fragments(node).collect()
    }

    /// The size of the area that the document's boxes cover from its origin,
    /// in CSS px, as of the last [`update_layout`](Self::update_layout).
    ///
    /// It is at least the size of the viewport without its scrollbars. Boxes
    /// with `position: fixed` do not count, because they do not scroll.
    pub fn content_size(&self) -> (f32, f32) {
        self.boxes.content_size
    }

    /// The size of the border box of `owner` in CSS px, as of the last
    /// [`update_layout`](Self::update_layout), if it has a box of its own.
    pub(crate) fn box_size(&self, owner: Owner) -> Option<(f32, f32)> {
        let rect = self.boxes.get(self.boxes.box_of(owner)?).rect?;
        Some((rect.width, rect.height))
    }

    /// The bounding boxes of the elements `nodes` in CSS px of the viewport,
    /// through transforms and scroll offsets, as of the last update. `None`
    /// for an element that has no box or no area.
    ///
    /// For an inline element this is the bounding box of its
    /// [`border_box`](Self::border_box), taken through the transforms around
    /// its first inline root.
    pub(crate) fn transformed_boxes(&self, nodes: &[NodeId]) -> Vec<Option<Rect>> {
        self.with_scene(|scene, scale| {
            nodes
                .iter()
                .map(|&node| {
                    let (rect, space) = match self.boxes.box_of(node) {
                        Some(id) => (scene.rect(id)?, scene.space(id)),
                        None => {
                            let root = *self.boxes.inline_roots(node).first()?;
                            let space = scene.step_space(paint::Step::Text(root, 0));
                            (self.border_box(node)?, space)
                        }
                    };
                    viewport_rect(scene, scale, rect, space)
                })
                .collect()
        })
    }

    /// The boxes of an inline element or text on each line, in CSS px from the
    /// document's origin.
    fn fragments(&self, node: NodeId) -> impl Iterator<Item = Rect> + '_ {
        self.boxes
            .inline_roots(node)
            .iter()
            .filter_map(|&root| Some((self.boxes.get(root).rect?, self.boxes.inline(root)?)))
            .flat_map(move |(origin, inline)| {
                inline
                    .fragments_of(node)
                    .map(move |fragment| fragment.rect.translate(origin))
            })
    }
}

/// The bounding box in the viewport of `rect`, a rectangle in the space
/// `space` of `scene`, both in CSS px. `None` if the space has no area.
pub(super) fn viewport_rect(
    scene: &KeptScene,
    scale: f32,
    rect: Rect,
    space: Option<u32>,
) -> Option<Rect> {
    let Some(space) = space else {
        return Some(rect);
    };
    // Spaces map physical pixels.
    let absolute = scene.spaces().get(space as usize)?.absolute?;
    let pixels = Rect {
        x: rect.x * scale,
        y: rect.y * scale,
        width: rect.width * scale,
        height: rect.height * scale,
    };
    let bounds = absolute.bounds(pixels);
    Some(Rect {
        x: bounds.x / scale,
        y: bounds.y / scale,
        width: bounds.width / scale,
        height: bounds.height / scale,
    })
}
