//! Hit testing: which elements are at a point.
//!
//! It walks the steps of the painting order from the last to the first. For
//! each point it asks a [`HitGrid`] which steps can be near it, and tests only
//! those.
//!
//! As Chromium's `elementsFromPoint`, it does not test the point itself but the
//! square of 1 CSS px whose top left corner is the point. So a box from x = 10
//! to 60 is hit at 9.5 and at 59.5, but not at 9 or 60.
//!
//! What is hit there:
//!
//! - a box whose border box the square meets, less its round corners,
//! - an inline element, on each of its lines,
//! - the element of a text, on each line of the text,
//! - the block container of a line, from the start of the line's content to its
//!   end.
//!
//! All of these are only hit where nothing clips them. A box that is not
//! visible or has `pointer-events: none` is not hit, but one that is merely
//! transparent is. For a text, the `pointer-events` of its element counts.

mod area;
mod grid;

use std::{collections::HashSet, ops::ControlFlow};

pub(crate) use grid::HitGrid;

use super::{
    Radii,
    geometry::ALL_SIDES,
    line_box::{LineBox, line_boxes},
    stacking::{KeptScene, Step},
};
use crate::{
    NodeId, Owner, Rect,
    css::values::PointerEvents,
    layout::{BoxId, InlineLayout},
    style::ComputedStyle,
};
use area::{Area, Areas};

/// The elements at the point `(x, y)` in CSS px from the document's origin,
/// topmost first. The [module doc](self) says what is hit.
///
/// Each element comes once, and the root element is always the last one,
/// whatever its `pointer-events`. A hit on a pseudo-element is one on its
/// element. The element is then listed again for its own box, unless that comes
/// right after it.
pub(crate) fn elements_at(scene: &KeptScene, x: f32, y: f32, scale: f32) -> Vec<NodeId> {
    // As `elementsFromPoint` over the scrollbars of the viewport (recorded from
    // Chromium).
    if scene.on_viewport_bars(x, y) {
        return Vec::new();
    }
    let mut found: Vec<Owner> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |owner: Owner| {
        if seen.insert(owner) {
            found.push(owner);
        }
    };
    visit_hits(scene, x, y, scale, |owner| {
        add(owner);
        ControlFlow::Continue(())
    });
    if let Some(html) = scene.dom.document_element() {
        add(html.into());
    }
    let mut elements: Vec<NodeId> = found.into_iter().map(Owner::node).collect();
    elements.dedup();
    elements
}

/// The topmost element or pseudo-element at the point `(x, y)`, which is the
/// first of [`elements_at`]. Over the scrollbars of the viewport it is the root
/// element.
pub(crate) fn element_at(scene: &KeptScene, x: f32, y: f32, scale: f32) -> Option<Owner> {
    let mut first = None;
    if !scene.on_viewport_bars(x, y) {
        visit_hits(scene, x, y, scale, |owner| {
            first = Some(owner);
            ControlFlow::Break(())
        });
    }
    first.or_else(|| scene.dom.document_element().map(Owner::from))
}

/// Calls `hit` with each element or pseudo-element at the point `(x, y)`,
/// topmost first, until it breaks. The same one can come more than once, and
/// the root element comes only where it is hit itself.
fn visit_hits(
    scene: &KeptScene,
    x: f32,
    y: f32,
    scale: f32,
    mut hit: impl FnMut(Owner) -> ControlFlow<()>,
) {
    let test = HitTest {
        scene,
        areas: Areas::new(scene.spaces(), x, y, scale),
    };
    let steps = scene.steps();
    // Kept from step to step for its memory.
    let mut spans = Vec::new();
    match scene.grid {
        Some(grid) => grid.visit(x, y, |index| match steps.get(index) {
            Some(&step) => test.step(step, &mut spans, &mut hit),
            None => ControlFlow::Continue(()),
        }),
        None => {
            for &step in steps.iter().rev() {
                if test.step(step, &mut spans, &mut hit).is_break() {
                    return;
                }
            }
        }
    }
}

/// The test of one point against the steps of a scene.
struct HitTest<'a> {
    scene: &'a KeptScene<'a>,
    /// What the point is in each space.
    areas: Areas,
}

impl HitTest<'_> {
    /// Calls `hit` with each element that the point hits in what `step`
    /// paints. `spans` is memory to work with.
    fn step(
        &self,
        step: Step,
        spans: &mut Vec<u32>,
        hit: &mut impl FnMut(Owner) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let Some(area) = self.areas.get(self.scene.step_space(step)) else {
            return ControlFlow::Continue(());
        };
        match step {
            Step::BeginGroup(..) | Step::EndGroup(_) => ControlFlow::Continue(()),
            Step::Box(id) | Step::Replaced(id) => match self.hit_box(id, area) {
                Some(node) => hit(node),
                None => ControlFlow::Continue(()),
            },
            Step::Span(root, _) | Step::InlineBoxes(root, _) | Step::Text(root, _) => {
                self.inline_step(step, root, area, spans, hit)
            }
        }
    }

    /// The element of the box `id`, if `area` hits it.
    fn hit_box(&self, id: BoxId, area: Area) -> Option<Owner> {
        let scene = self.scene;
        // The cheap test comes first, as most boxes are elsewhere.
        let rect = scene.rect(id).filter(|&rect| area.meets(rect))?;
        let node = scene.node(id)?;
        let style = scene.visible_style(node).filter(|style| is_target(style))?;
        let is_hit = !self.is_clipped(scene.box_clip(id))
            && area.meets_rounded(rect, Radii::of_box(style, rect, 1.0, ALL_SIDES));
        is_hit.then_some(node)
    }

    /// The same as [`step`](Self::step) for a step of the inline root `root`.
    fn inline_step(
        &self,
        step: Step,
        root: BoxId,
        area: Area,
        spans: &mut Vec<u32>,
        hit: &mut impl FnMut(Owner) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let scene = self.scene;
        let Some((inline, origin)) = scene.inline(root) else {
            return ControlFlow::Continue(());
        };
        if self.is_clipped(scene.content_clip(root)) {
            return ControlFlow::Continue(());
        }
        spans.clear();
        match step {
            Step::Span(_, span) => spans.push(span),
            Step::InlineBoxes(_, layer) => spans.extend(inline.layer_elements(layer)),
            Step::Text(_, layer) => spans.extend(inline.layer_texts(layer)),
            Step::Box(_) | Step::Replaced(_) | Step::BeginGroup(..) | Step::EndGroup(_) => {}
        }
        let is_text = matches!(step, Step::Text(..));
        for &span in spans.iter().rev() {
            let found = if is_text {
                self.hit_text(inline, span, origin, area)
            } else {
                self.hit_inline_element(inline, span, origin, area)
            };
            if let Some(node) = found {
                hit(node)?;
            }
        }
        // The lines themselves are behind all that is on them.
        if step == Step::InlineBoxes(root, 0)
            && scene
                .visible_style(inline.style_node)
                .is_some_and(is_target)
            && inline
                .line_boxes()
                .any(|line| area.meets(line.translate(origin)))
        {
            hit(inline.style_node)?;
        }
        ControlFlow::Continue(())
    }

    /// The element of the text `span`, if `area` hits the text.
    fn hit_text(
        &self,
        inline: &InlineLayout,
        span: u32,
        origin: Rect,
        area: Area,
    ) -> Option<Owner> {
        let run = inline.run(span)?;
        let is_hit = run.visible
            && inline
                .span_fragments(span)
                .any(|fragment| area.meets(fragment.rect.translate(origin)));
        if !is_hit {
            return None;
        }
        let element = run.node.element(self.scene.dom)?;
        let style = self.scene.styles.of(element)?;
        is_target(style).then_some(element)
    }

    /// The inline element of `span`, if `area` hits one of its line boxes.
    fn hit_inline_element(
        &self,
        inline: &InlineLayout,
        span: u32,
        origin: Rect,
        area: Area,
    ) -> Option<Owner> {
        let run = inline.run(span)?;
        let style = self
            .scene
            .visible_style(run.node)
            .filter(|style| is_target(style))?;
        line_boxes(inline, span, origin)
            .any(|LineBox { rect, edges }| {
                let radii = Radii::of_box(style, rect, 1.0, edges.rounded_corners());
                area.meets_rounded(rect, radii)
            })
            .then_some(run.node)
    }

    /// Whether `clip` or one of the clips around it cuts the point off.
    fn is_clipped(&self, clip: Option<u32>) -> bool {
        let clips = self.scene.clips();
        let mut next = clip.and_then(|clip| clips.get(clip as usize));
        while let Some(clip) = next {
            if self
                .areas
                .get(clip.space)
                .is_none_or(|area| !area.meets_rounded(clip.hit, clip.radii))
            {
                return true;
            }
            next = clip.parent.and_then(|parent| clips.get(parent as usize));
        }
        false
    }
}

/// Whether an element of `style` can be hit.
fn is_target(style: &ComputedStyle) -> bool {
    style.pointer_events == PointerEvents::Auto
}
