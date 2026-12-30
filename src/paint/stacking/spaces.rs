//! Spaces: the coordinate systems that transforms and scrolling make.
//!
//! Each space maps to the one around it. What moves is only the map, so a
//! scroll or an animated transform leaves the items in the space as they are.
//!
//! As in Chromium, a transformed box is moved to whole pixels of the space
//! around it, unless its transform only translates. Scrolling moves by whole
//! pixels.

use super::{Scene, SceneParts};
use crate::{
    NodeId, Owner, Rect,
    layout::{Axis, Bars, BoxId, BoxTree, SplitElement, Thumb},
    paint::{
        geometry::moved,
        transform::{SnappedOrigin, Transform},
    },
    style::ComputedStyle,
};

/// A coordinate system that boxes are placed in.
pub(crate) struct Space {
    /// The space around it. `None` for the document.
    pub(in crate::paint) parent: Option<u32>,
    /// From pixels of this space to pixels of the space around it.
    pub(in crate::paint) local: Transform,
    /// From pixels of this space to pixels of the document. `None` if that
    /// leaves no area: then nothing in the space paints or is hit.
    pub(crate) absolute: Option<Transform>,
    /// How far things in the space are from where layout placed them, in CSS
    /// px. This puts a transformed box on whole pixels.
    pub(in crate::paint) shift: (f32, f32),
    pub(super) source: SpaceSource,
}

/// What makes a space and decides about its transform.
#[derive(Clone, Copy)]
pub(super) enum SpaceSource {
    /// A transformed box.
    Transform(BoxId),
    /// The scroll offset of the element. For the viewport this is `html`.
    Scroll(NodeId),
    /// The scroll offset of the element `node`, which moves the thumb of one
    /// of its scrollbars.
    Thumb {
        node: NodeId,
        axis: Axis,
        thumb: Thumb,
    },
}

/// The scrollbars of a scroll container or of the viewport.
pub(in crate::paint) struct SceneBars {
    /// The element that scrolls.
    pub(in crate::paint) node: NodeId,
    pub(in crate::paint) bars: Bars,
    /// The space that the thumb of each axis moves in, if it has one.
    pub(in crate::paint) thumbs: [Option<u32>; 2],
}

impl Space {
    /// The transform as a display list holds it. A space without an area has
    /// no items, so any transform does.
    pub(in crate::paint) fn shown_transform(&self) -> Transform {
        self.absolute.unwrap_or(Transform::IDENTITY)
    }

    /// Computes the map to the document again, after `local` or that of the
    /// space around it, `outer`, changed.
    ///
    /// Returns whether it changed. `None` if the content of the space appears
    /// or disappears, which needs other items.
    fn update_absolute(&mut self, outer: Option<Transform>) -> Option<bool> {
        let absolute = absolute_transform(outer, self.local);
        if absolute.is_some() != self.absolute.is_some() {
            return None;
        }
        let changed = absolute != self.absolute;
        self.absolute = absolute;
        Some(changed)
    }
}

impl SceneParts {
    /// The map from `space` to the document, and how far things in it are from
    /// where layout placed them.
    fn outer(&self, space: Option<u32>) -> (Option<Transform>, (f32, f32)) {
        match space {
            Some(space) => {
                let space = &self.spaces[space as usize];
                (space.absolute, space.shift)
            }
            None => (Some(Transform::IDENTITY), (0.0, 0.0)),
        }
    }

    /// Adds a space inside `parent` and returns its index. `moved` is how far
    /// things in it are from where they would be in `parent`, in CSS px.
    pub(super) fn add_space(
        &mut self,
        parent: Option<u32>,
        local: Transform,
        moved: (f32, f32),
        source: SpaceSource,
    ) -> u32 {
        let (outer, shift) = self.outer(parent);
        self.spaces.push(Space {
            parent,
            local,
            absolute: absolute_transform(outer, local),
            shift: (shift.0 + moved.0, shift.1 + moved.1),
            source,
        });
        self.spaces.len() as u32 - 1
    }

    /// Moves the content of the scroll containers to the scroll offsets that
    /// `boxes` holds.
    ///
    /// If nothing but scroll offsets changed since the layout, the result is
    /// the same as a new scene. Returns whether a transform changed. `None` if
    /// content appears or disappears, which needs a new scene.
    pub(in crate::paint) fn rescroll(&mut self, boxes: &BoxTree, scale: f32) -> Option<bool> {
        let mut changed = false;
        for index in 0..self.spaces.len() {
            let (outer, _) = self.outer(self.spaces[index].parent);
            let space = &mut self.spaces[index];
            match space.source {
                SpaceSource::Scroll(node) => space.local = scroll_transform(boxes, node, scale),
                SpaceSource::Thumb { node, axis, thumb } => {
                    space.local = thumb_transform(boxes, node, axis, thumb, scale);
                }
                SpaceSource::Transform(_) => {}
            }
            changed |= space.update_absolute(outer)?;
        }
        Some(changed)
    }
}

impl Scene<'_> {
    /// Adds the space that the box `id` makes if it is transformed, inside the
    /// one that the box is in so far.
    pub(super) fn add_transform_space(&mut self, id: BoxId, scale: f32) -> Option<u32> {
        let style = self.style(id).filter(|style| style.is_transformed())?;
        let BoxTransform { local, moved } = BoxTransform::of(style, self.rect(id)?, scale)?;
        let parent = self.parts.place(id).space;
        let source = SpaceSource::Transform(id);
        Some(self.parts.add_space(parent, local, moved, source))
    }

    /// Adds the space inside `parent` for the content of the scroll container
    /// `node`.
    pub(super) fn add_scroll_space(
        &mut self,
        parent: Option<u32>,
        node: NodeId,
        scale: f32,
    ) -> u32 {
        let local = scroll_transform(self.boxes, node, scale);
        let source = SpaceSource::Scroll(node);
        self.parts.add_space(parent, local, (0.0, 0.0), source)
    }

    /// The scrollbars `bars` of the scroll container `node`, which are in the
    /// space `parent`. Adds a space for each thumb.
    pub(super) fn add_bars(
        &mut self,
        parent: Option<u32>,
        node: NodeId,
        bars: Bars,
        scale: f32,
    ) -> SceneBars {
        let mut thumbs = [None; 2];
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let Some(thumb) = bars.bars[axis.index()].and_then(|bar| bar.thumb) else {
                continue;
            };
            let local = thumb_transform(self.boxes, node, axis, thumb, scale);
            let source = SpaceSource::Thumb { node, axis, thumb };
            let space = self.parts.add_space(parent, local, (0.0, 0.0), source);
            thumbs[axis.index()] = Some(space);
        }
        SceneBars { node, bars, thumbs }
    }

    /// Brings the transforms of the spaces and the opacities of split inline
    /// elements up to the styles.
    ///
    /// For a restyling that changed only transforms and opacities, those of
    /// `owners` among others. Returns for each space whether its transform
    /// changed. `None` if a space would appear or disappear, or if its content
    /// would do so or move within it, which needs a new scene.
    pub(in crate::paint) fn update_transforms(
        &mut self,
        owners: &[Owner],
        scale: f32,
    ) -> Option<Vec<bool>> {
        if owners.iter().any(|&owner| self.lacks_space(owner)) {
            return None;
        }
        let mut changed = vec![false; self.parts.spaces.len()];
        for index in 0..self.parts.spaces.len() {
            let (outer, shift) = self.parts.outer(self.parts.spaces[index].parent);
            if let SpaceSource::Transform(id) = self.parts.spaces[index].source {
                let rect = self.boxes.boxes.get(id.index())?.rect?;
                let transform = BoxTransform::of(self.style(id)?, moved(rect, shift), scale)?;
                let (x, y) = transform.moved;
                let space = &mut self.parts.spaces[index];
                if (shift.0 + x, shift.1 + y) != space.shift {
                    return None;
                }
                space.local = transform.local;
            }
            changed[index] = self.parts.spaces[index].update_absolute(outer)?;
        }
        self.find_split_opacities();
        Some(changed)
    }

    /// Whether `owner` is transformed but its box has no space, because its
    /// transform was an identity.
    fn lacks_space(&self, owner: Owner) -> bool {
        let Some(id) = self.boxes.box_of(owner) else {
            return false;
        };
        let makes = |space: u32| {
            let source = self.parts.spaces[space as usize].source;
            matches!(source, SpaceSource::Transform(made_by) if made_by == id)
        };
        self.style(id).is_some_and(ComputedStyle::is_transformed)
            && !self.parts.place(id).space.is_some_and(makes)
    }

    /// Finds how much shows of each inline element that a block splits.
    pub(super) fn find_split_opacities(&mut self) {
        let opacities = &mut self.parts.split_opacities;
        opacities.clear();
        for &SplitElement { element, parent } in self.boxes.split_elements() {
            let style = self.styles.of(element);
            let own = style.map_or(1.0, |style| style.rare.opacity);
            let around = parent.and_then(|parent| opacities.get(parent as usize));
            let around = around.copied().unwrap_or(1.0);
            opacities.push(own * around);
        }
    }
}

/// The map from a space to the document, through the one around it, which maps
/// by `outer`. `None` if that leaves no area.
fn absolute_transform(outer: Option<Transform>, local: Transform) -> Option<Transform> {
    outer
        .map(|outer| outer.then_inner(local))
        .filter(|absolute| absolute.inverse().is_some())
}

/// The map of the space that a transformed box makes.
struct BoxTransform {
    /// From pixels of the space to pixels of the one around it.
    local: Transform,
    /// How far the box moves to be on whole pixels, in CSS px.
    moved: (f32, f32),
}

impl BoxTransform {
    /// The map for a box of `style` with the border box `rect`, in CSS px of
    /// the space around it. `None` for an identity, which makes no space.
    ///
    /// As in Chromium, a box that is only translated is not moved to whole
    /// pixels: its fraction counts for where its content snaps.
    fn of(style: &ComputedStyle, rect: Rect, scale: f32) -> Option<BoxTransform> {
        let size = (rect.width * scale, rect.height * scale);
        let transform = Transform::of(style, size, scale);
        if transform == Transform::IDENTITY {
            return None;
        }
        if transform.is_translation() {
            return Some(BoxTransform {
                local: transform,
                moved: (0.0, 0.0),
            });
        }
        let SnappedOrigin {
            corner: (x, y),
            moved,
        } = SnappedOrigin::of(rect, scale);
        let (across, down) = Transform::origin(style, size, scale);
        Some(BoxTransform {
            local: transform.around(x + across, y + down),
            moved,
        })
    }
}

/// The map that moves the content of the scroll container `node` by its scroll
/// offset, in whole pixels.
fn scroll_transform(boxes: &BoxTree, node: NodeId, scale: f32) -> Transform {
    let (x, y) = scroll_offset(boxes, node);
    translation(-(x * scale).round(), -(y * scale).round())
}

/// The map that moves a scrollbar's thumb along `axis` to where the scroll
/// offset of `node` puts it, in whole pixels.
fn thumb_transform(
    boxes: &BoxTree,
    node: NodeId,
    axis: Axis,
    thumb: Thumb,
    scale: f32,
) -> Transform {
    let (x, y) = scroll_offset(boxes, node);
    match axis {
        Axis::Horizontal => translation((thumb.position(x) * scale).round(), 0.0),
        Axis::Vertical => translation(0.0, (thumb.position(y) * scale).round()),
    }
}

fn scroll_offset(boxes: &BoxTree, node: NodeId) -> (f32, f32) {
    boxes.scroll_offsets.get(&node).copied().unwrap_or_default()
}

fn translation(x: f32, y: f32) -> Transform {
    let [a, b, c, d, ..] = Transform::IDENTITY.0;
    Transform([a, b, c, d, x, y])
}
