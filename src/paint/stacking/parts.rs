//! The data of a scene, without the document it was made from.

use super::{Space, Step, clips::SceneClip, layering::Layering, spaces::SceneBars};
use crate::{
    NodeId, Rect,
    layout::{BoxId, BoxTree},
    paint::{geometry::moved, transform::Transform},
    style::BarStyles,
};

/// The painting order, spaces and clips of one layout.
///
/// They are kept after painting, for hit testing and to paint parts of the same
/// layout again. All steps, clips and spaces of the top layer come after those
/// of the document, so that it can be replaced alone.
#[derive(Default)]
pub(crate) struct SceneParts {
    /// The steps in painting order.
    pub(in crate::paint) steps: Vec<Step>,
    /// The clips. Those in the same space are merged as
    /// [`Clip`](crate::paint::Clip) says.
    pub(in crate::paint) clips: Vec<SceneClip>,
    /// The spaces, each after the one around it.
    pub(in crate::paint) spaces: Vec<Space>,
    /// The space and clip of each box, by index.
    pub(super) places: Vec<BoxPlace>,
    /// The scroll containers with scrollbars, sorted by the index of their
    /// boxes.
    pub(in crate::paint) scrollbars: Vec<(BoxId, SceneBars)>,
    pub(in crate::paint) viewport_bars: Option<ViewportBars>,
    /// The element whose background paints the canvas.
    pub(in crate::paint) canvas: Option<NodeId>,
    /// How each box takes part in stacking, by index.
    pub(super) layerings: Vec<Layering>,
    /// How much shows of each inline element that a block splits, together
    /// with the split elements around it. The order is that of
    /// [`BoxTree::split_elements`].
    pub(super) split_opacities: Vec<f32>,
    pub(in crate::paint) top: TopLayer,
}

/// Which space and clip a box and its content are in.
#[derive(Clone, Copy, Default)]
pub(super) struct BoxPlace {
    /// The space of the box.
    pub(super) space: Option<u32>,
    /// The space of its content. It differs from that of the box in a scroll
    /// container.
    pub(super) content_space: Option<u32>,
    /// The clip of its background and border.
    pub(super) clip: Option<u32>,
    /// The clip of its content: its inline content, and the boxes whose
    /// containing block it is.
    pub(super) content_clip: Option<u32>,
}

/// The scrollbars of the viewport, which paint above everything but the top
/// layer.
pub(in crate::paint) struct ViewportBars {
    pub(in crate::paint) bars: SceneBars,
    /// The styles of their parts, if `::-webkit-scrollbar` rules match.
    pub(in crate::paint) styles: Option<Box<BarStyles>>,
}

/// Where the top layer starts in the lists of a scene, and which boxes it
/// holds.
#[derive(Default)]
pub(in crate::paint) struct TopLayer {
    pub(in crate::paint) steps: usize,
    pub(in crate::paint) clips: usize,
    pub(in crate::paint) spaces: usize,
    pub(in crate::paint) boxes: Vec<BoxId>,
}

impl SceneParts {
    /// The space and clip of the box `id`.
    pub(super) fn place(&self, id: BoxId) -> BoxPlace {
        self.places.get(id.index()).copied().unwrap_or_default()
    }

    /// The clip of the background and border of the box `id`.
    pub(in crate::paint) fn box_clip(&self, id: BoxId) -> Option<u32> {
        self.place(id).clip
    }

    /// The clip of the content of the box `id`.
    pub(in crate::paint) fn content_clip(&self, id: BoxId) -> Option<u32> {
        self.place(id).content_clip
    }

    /// The space that `step` paints in.
    pub(in crate::paint) fn step_space(&self, step: Step) -> Option<u32> {
        let place = self.places.get(step.owner().index())?;
        match step {
            Step::Span(..) | Step::InlineBoxes(..) | Step::Text(..) => place.content_space,
            Step::Box(_) | Step::Replaced(_) | Step::BeginGroup(..) | Step::EndGroup(_) => {
                place.space
            }
        }
    }

    /// Whether anything in `space` can be seen: whether its transform leaves
    /// an area.
    pub(in crate::paint) fn shows(&self, space: Option<u32>) -> bool {
        space.is_none_or(|space| self.spaces[space as usize].absolute.is_some())
    }

    /// The border box of the box `id` of `boxes`, in CSS px of its space.
    pub(super) fn rect(&self, boxes: &BoxTree, id: BoxId) -> Option<Rect> {
        let rect = boxes.boxes.get(id.index())?.rect?;
        let Some(space) = self.places.get(id.index()).and_then(|place| place.space) else {
            return Some(rect);
        };
        Some(moved(rect, self.spaces.get(space as usize)?.shift))
    }

    /// The transform of each space, as a display list holds them.
    pub(in crate::paint) fn transforms(&self) -> impl Iterator<Item = Transform> + '_ {
        self.spaces.iter().map(Space::shown_transform)
    }
}
