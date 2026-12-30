//! Builds a display list by painting the steps of a [`Scene`].
//!
//! [`Builder`] walks the steps. Each file here adds the methods to paint one
//! kind of thing:
//!
//! | File | What it paints |
//! | --- | --- |
//! | `boxes` | the shadows, background and border of a box |
//! | `images` | the images of backgrounds, borders and `<img>` |
//! | `inline` | inline elements, line by line |
//! | `text` | text, with the selection, the caret and what an input method composes |
//! | `scrollbars` | scrollbars |
//! | `controls` | form controls in the default look |
//! | `select` | the arrow and the picker of a select |
//! | `slider` | the track and thumb of a range |
//! | `progress` | progress bars |
//! | `groups` | the groups of what fades |
//! | `digest` | digests of text, to notice when it changes |

mod boxes;
mod controls;
mod digest;
mod groups;
mod images;
mod inline;
mod progress;
mod scrollbars;
mod select;
mod slider;
mod text;

use std::{collections::HashMap, sync::OnceLock, time::Duration};

pub(super) use digest::list_digest;
pub(crate) use progress::sweeps;

use super::{
    Clip, DisplayList, Item, Paint, Radii, Transform, bytes,
    geometry::{hairline, round, snap},
    kept::{Kept, PaintedGroup, PaintedStep, StepsByBox},
    stacking::{Scene, Step},
};
use crate::{
    Dom, Owner, Rect, Viewport,
    css::values::Color,
    image::Images,
    layout::{BoxId, BoxTree},
    limits::MAX_PAINT_ITEMS,
    style::Styles,
};
use groups::OpenGroup;
use inline::Row;

/// Builds the display list of `boxes`, which are laid out from `dom` with
/// `styles` in `viewport`. Its revision is 0. `time` is the time of the
/// document's clock.
///
/// The second result is what [`repaint`](super::repaint()) and the methods of
/// [`Kept`] need to update the list later.
pub(crate) fn build(
    dom: &Dom,
    boxes: &BoxTree,
    styles: &Styles,
    images: &Images,
    viewport: Viewport,
    time: Duration,
) -> (DisplayList, Kept) {
    let scale = viewport.scale;
    let mut scene = Scene::new(dom, boxes, styles, scale);
    scene.time = time;
    let pixels = |length: f32| round(length * scale).max(0.0) as u32;
    let list = DisplayList {
        size: (pixels(viewport.width), pixels(viewport.height)),
        clips: list_clips(&scene, 0, scale).collect(),
        transforms: scene.parts.transforms().collect(),
        items: Vec::with_capacity(scene.parts.steps.len().min(MAX_PAINT_ITEMS)),
        ..DisplayList::default()
    };
    let digests = vec![None; boxes.boxes.len()];
    let mut builder = Builder::new(&scene, images, scale, list, digests, 0);
    let (painted, top_items) = builder.document();
    let Finished {
        mut list,
        digests,
        weight,
        groups,
    } = builder.finish();
    list.text = list_digest(&digests, scale);
    list.flattened = groups::limit_pictures(&mut list.items);
    let kept = Kept {
        grid: OnceLock::new(),
        painted,
        steps_by_box: StepsByBox::new(&scene.parts.steps, boxes.boxes.len()),
        digests,
        weight,
        groups,
        top_items,
        scene: scene.into_parts(),
    };
    (list, kept)
}

/// The clips of `scene` from the index `first` on, as a display list holds
/// them.
pub(super) fn list_clips(scene: &Scene, first: usize, scale: f32) -> impl Iterator<Item = Clip> {
    scene.parts.clips[first..].iter().map(move |clip| Clip {
        rect: snap(clip.rect, scale),
        radii: clip.pixel_radii,
        transform: clip.space,
        parent: clip.parent,
    })
}

/// Which element an item paints for, and what clips it.
#[derive(Clone, Copy)]
struct Target {
    node: Owner,
    clip: Option<u32>,
}

/// Paints steps of a scene into a display list.
pub(super) struct Builder<'a> {
    scene: &'a Scene<'a>,
    images: &'a Images,
    scale: f32,
    list: DisplayList,
    /// The space that items are painted in. It becomes their transform.
    space: Option<u32>,
    /// By box, the digest of the text of an inline root, once it has a text
    /// item.
    digests: Vec<Option<u64>>,
    /// How much the items count toward [`MAX_PAINT_ITEMS`].
    weight: usize,
    /// The groups that are open. Those inside a hidden group are not here, but
    /// counted in `hidden`.
    open_groups: Vec<OpenGroup>,
    /// How many groups are open that do not show, because of their own opacity
    /// or that of one around them.
    hidden: usize,
    /// All groups so far, in the order of their steps.
    groups: Vec<PaintedGroup>,

    // Memory that is used again.
    /// The rows of the inline elements that needed one.
    rows: HashMap<Owner, Row>,
    /// The place of boxes among their siblings, as far as rows needed it.
    sibling_places: HashMap<BoxId, usize>,
    /// The images of the background that is being painted. Empty in between.
    layers: Vec<Item>,
}

/// What a [`Builder`] painted.
pub(super) struct Finished {
    pub(super) list: DisplayList,
    pub(super) digests: Vec<Option<u64>>,
    pub(super) weight: usize,
    pub(super) groups: Vec<PaintedGroup>,
}

/// What [`Builder::single_step`] painted.
pub(super) struct SingleStep {
    pub(super) items: Vec<Item>,
    /// How much they count toward [`MAX_PAINT_ITEMS`].
    pub(super) weight: usize,
    pub(super) adds_clip: bool,
}

impl<'a> Builder<'a> {
    /// A builder that adds to `list`. `digests` and `weight` are those of the
    /// items that are already painted.
    pub(super) fn new(
        scene: &'a Scene<'a>,
        images: &'a Images,
        scale: f32,
        list: DisplayList,
        digests: Vec<Option<u64>>,
        weight: usize,
    ) -> Builder<'a> {
        Builder {
            scene,
            images,
            scale,
            list,
            space: None,
            digests,
            weight,
            open_groups: Vec::new(),
            hidden: 0,
            groups: Vec::new(),
            rows: HashMap::new(),
            sibling_places: HashMap::new(),
            layers: Vec::new(),
        }
    }

    pub(super) fn finish(self) -> Finished {
        Finished {
            list: self.list,
            digests: self.digests,
            weight: self.weight,
            groups: self.groups,
        }
    }

    /// Paints the whole scene. Returns what each step painted, and where the
    /// items of the top layer start.
    fn document(&mut self) -> (Vec<PaintedStep>, usize) {
        let scene = self.scene;
        let mut painted = Vec::with_capacity(scene.parts.steps.len());
        let (mut steps, top) = scene.parts.steps.split_at(scene.parts.top.steps);
        // The opacity of the root element fades the canvas too.
        if let [Step::BeginGroup(root, _), rest @ ..] = steps {
            self.begin_group(*root, 0);
            painted.push(PaintedStep::default());
            steps = rest;
        }
        if self.hidden == 0
            && let Some(node) = scene.parts.canvas
            && let Some(style) = scene.styles.get(node, None)
        {
            self.canvas(node.into(), style);
        }
        self.steps(steps, &mut painted);
        // The scrollbars of the viewport are above the document and do not
        // scroll.
        if let Some(viewport) = &scene.parts.viewport_bars {
            self.space = None;
            self.scrollbars(&viewport.bars, (0.0, 0.0), None);
        }
        let top_items = self.list.items.len();
        self.steps(top, &mut painted);
        (painted, top_items)
    }

    /// Paints `steps`, each in its space and group, and adds what each painted
    /// to `painted`.
    pub(super) fn steps(&mut self, steps: &[Step], painted: &mut Vec<PaintedStep>) {
        for &step in steps {
            match step {
                Step::BeginGroup(id, span) => self.begin_group(id, span),
                Step::EndGroup(_) => self.end_group(),
                _ => {}
            }
            let space = self.scene.parts.step_space(step);
            let shown = self.hidden == 0 && self.scene.parts.shows(space) && !step.is_group();
            let first_item = self.list.items.len();
            let clips = self.list.clips.len();
            let weight = self.weight;
            if shown {
                self.step(step);
            }
            painted.push(PaintedStep {
                items: first_item..self.list.items.len(),
                weight: self.weight - weight,
                adds_clip: self.list.clips.len() > clips,
                in_group: !self.open_groups.is_empty(),
                shown,
            });
        }
    }

    /// Paints `step` alone, outside of any group, and takes its items out of
    /// the list.
    pub(super) fn single_step(&mut self, step: Step) -> SingleStep {
        let clips = self.list.clips.len();
        let weight = self.weight;
        self.step(step);
        SingleStep {
            items: std::mem::take(&mut self.list.items),
            weight: self.weight - weight,
            adds_clip: self.list.clips.len() > clips,
        }
    }

    fn step(&mut self, step: Step) {
        self.space = self.scene.parts.step_space(step);
        match step {
            Step::BeginGroup(..) | Step::EndGroup(_) => {}
            Step::Box(id) => self.box_step(id),
            Step::Replaced(id) => self.replaced(id),
            Step::Span(root, span) => self.inline_elements(root, [span]),
            Step::InlineBoxes(root, layer) => {
                if let Some(inline) = self.scene.boxes.inline(root) {
                    self.inline_elements(root, inline.layer_elements(layer));
                }
            }
            Step::Text(root, layer) => self.text(root, layer),
        }
    }

    /// Adds `item` to the list, unless the list is full.
    fn push(&mut self, item: Item) {
        self.add_weight(match &item {
            Item::Image {
                paint: Paint::Gradient(gradient),
                ..
            } => 1 + gradient.stops.len(),
            _ => 1,
        });
        if self.list.cut {
            return;
        }
        if let Some(group) = self.open_groups.last_mut() {
            group.add(matches!(item, Item::Text { .. }));
        }
        self.list.items.push(item);
    }

    /// Counts `weight` toward [`MAX_PAINT_ITEMS`]. Once that is exceeded, the
    /// list is full and stays so: its items are then the first ones of the
    /// document, without gaps.
    fn add_weight(&mut self, weight: usize) {
        self.weight += weight;
        self.list.cut |= self.weight > MAX_PAINT_ITEMS;
    }

    /// Fills `rect` with `color`, unless that would not show.
    fn fill(&mut self, target: Target, rect: Rect, radii: Radii, color: Color) {
        let color = bytes(color);
        if color[3] == 0 || rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        self.push(Item::Fill {
            node: target.node,
            rect,
            radii,
            color,
            clip: target.clip,
            transform: self.space,
        });
    }

    /// Fills `rect` with `color` and draws a line of 1 CSS px along the inside
    /// of its edge. The corners have the radius `radius`.
    fn frame(&mut self, target: Target, rect: Rect, radius: f32, color: Color, edge: Color) {
        self.fill(target, rect, Radii::uniform(radius), color);
        self.push(Item::Border {
            node: target.node,
            rect,
            radii: Radii::uniform(radius),
            widths: [hairline(self.scale); 4],
            colors: [bytes(edge); 4],
            clip: target.clip,
            transform: self.space,
        });
    }

    /// The transform of the current space, if shadows in it are snapped to the
    /// pixels of the document.
    fn shadow_transform(&self) -> Option<Transform> {
        let transforms = &self.list.transforms;
        self.space
            .and_then(|index| transforms.get(index as usize).copied())
            .filter(|transform| transform.snaps_shadows())
    }
}
