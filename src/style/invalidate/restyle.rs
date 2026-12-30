//! Styles elements again, and notes what that changes.

use std::collections::HashSet;

use super::{
    Changes, Damage, Marks,
    damage::{
        bar_damage, changes_decorations, damage, may_restack, only_field_text_differs,
        only_tables_change, pseudo_damage,
    },
};
use crate::{
    ControlKind, Dom, NodeId, Owner,
    css::{PseudoElement, values::Display},
    style::{
        ComputedStyle, Report, Styler, Styles,
        animate::{BoxState, MotionContext, Motions, declares_animation, declares_transition},
    },
};

/// An element to style again.
struct Visit {
    node: NodeId,
    /// Whether its whole subtree is styled again too.
    subtree: bool,
    /// Whether it needs the cascade. Otherwise only its animations move.
    cascade: bool,
}

/// Which elements below an element its new style affects.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    Nothing,
    /// The children that inherit its transform.
    TransformHeirs,
    Children,
    Subtree,
}

/// One run over the elements to style again.
///
/// If the style of an element changed, its children are styled again too,
/// because they inherit from it. If only its transform or opacity changed,
/// only the children that inherit the transform are. A new font size of the
/// root element styles everything again, because `rem` follows it. The
/// pseudo-elements of an element are styled with it.
pub(crate) struct Restyler<'a, 's> {
    pub(crate) dom: &'a Dom,
    /// The root element of `dom`.
    pub(crate) root: Option<NodeId>,
    /// Where the styles are stored.
    pub(crate) styles: &'a mut Styles,
    pub(crate) styler: &'a mut Styler<'s>,
    /// The marked elements that are not styled yet.
    pub(crate) marks: Marks,
    pub(crate) motions: &'a mut Motions,
    /// The elements of `marks` that did not change themselves, but have an
    /// animation. They and their animated pseudo-elements take the animated
    /// style at the time of `motions`, without a cascade.
    pub(crate) resample: &'a HashSet<NodeId>,
    pub(crate) report: &'a mut Report<'a>,
    /// Takes what changed.
    pub(crate) changes: &'a mut Changes,
}

impl Restyler<'_, '_> {
    /// Styles the marked elements, each after its parent.
    pub(crate) fn run(mut self) {
        let mut order: Vec<(usize, NodeId)> = self
            .marks
            .keys()
            .map(|&node| (self.dom.depth(node), node))
            .collect();
        order.sort_unstable_by_key(|&(depth, node)| (depth, node.index()));
        let mut stack = Vec::new();
        // Each element is visited once: from its parent if that styles its
        // children, or else from here, after its ancestors.
        for (_, start) in order {
            let Some(subtree) = self.marks.remove(&start) else {
                continue;
            };
            stack.push(Visit {
                node: start,
                subtree,
                cascade: !self.resample.contains(&start),
            });
            while let Some(mut visit) = stack.pop() {
                if let Some(subtree) = self.marks.remove(&visit.node) {
                    visit.subtree |= subtree;
                    visit.cascade |= !self.resample.contains(&visit.node);
                }
                let reach = self.style_element(&visit);
                self.push_children(visit.node, reach, &mut stack);
            }
        }
    }

    /// Pushes the children of `node` that `reach` names, the first one on top.
    fn push_children(&self, node: NodeId, reach: Reach, stack: &mut Vec<Visit>) {
        if reach == Reach::Nothing {
            return;
        }
        let inherits_transform = |child: NodeId| {
            let style = self.styles.get(child, None);
            style.is_none_or(|style| style.inherits_transform)
        };
        let first = stack.len();
        let children = self.dom.children(node).filter(|&child| {
            self.dom.tag(child).is_some()
                && (reach != Reach::TransformHeirs || inherits_transform(child))
        });
        stack.extend(children.map(|child| Visit {
            node: child,
            subtree: reach == Reach::Subtree,
            cascade: true,
        }));
        stack[first..].reverse();
    }

    /// Styles an element with its scrollbars, pseudo-elements and control
    /// parts.
    fn style_element(&mut self, visit: &Visit) -> Reach {
        let node = visit.node;
        let resampled = if visit.cascade {
            None
        } else if self.motions.has(node.into()) {
            self.motions.resample(node.into())
        } else {
            // Only a pseudo-element of it moves.
            self.styles.get(node, None).cloned()
        };
        let is_cascaded = resampled.is_none();
        let style = match resampled {
            Some(style) => style,
            None => {
                let base = self.styler.style(self.styles, node, self.report);
                self.animated(node.into(), base)
            }
        };
        let old = self.styles.insert(node, self.dom.parent(node), style);
        let reach = self.note_element_change(node, old.as_ref());
        let restyles_subtree = visit.subtree || self.affects_subtree(node, old.as_ref());

        // The pseudo-elements inherit from the element.
        let refresh = is_cascaded || reach != Reach::Nothing;
        if refresh && (self.styler.has_pseudo() || self.styles.has_bars()) {
            self.style_scrollbars(node);
            // The scrollbars of the viewport, which the root element keeps,
            // may take their style from the body.
            if let Some(root) = self.root
                && Some(node) == self.dom.body()
                && self.dom.parent(node) == Some(root)
            {
                self.style_scrollbars(root);
            }
        }
        if self.styler.has_pseudo() || self.styles.has_pseudo() {
            for pseudo in PseudoElement::GENERATED {
                self.style_generated(node, pseudo, refresh);
            }
        }
        for &pseudo in control_parts(self.dom.control_kind(node)) {
            self.style_control_part(node, pseudo, refresh);
        }
        if restyles_subtree {
            Reach::Subtree
        } else {
            reach
        }
    }

    /// Notes what the new style of the element `node` changes from its style
    /// `old`. Returns which of its children inherit something new.
    fn note_element_change(&mut self, node: NodeId, old: Option<&ComputedStyle>) -> Reach {
        let (Some(old), Some(new)) = (old, self.styles.get(node, None)) else {
            self.changes.damaged.push((node.into(), Damage::Boxes));
            return Reach::Children;
        };
        let only_transform = new.differs_only_in_transform(old);
        // Such styles differ, so they need no comparison.
        if !only_transform && old == new {
            return Reach::Nothing;
        }
        if only_tables_change(old, new, only_transform) {
            self.changes.tables.push(node.into());
        } else {
            // The background of the root element or the body may paint the
            // canvas.
            let may_paint_canvas = || Some(node) == self.root || Some(node) == self.dom.body();
            self.changes.decorations |= changes_decorations(old, new);
            self.changes.restacked |= may_restack(old, new)
                || (may_paint_canvas() && old.has_background() != new.has_background());
            if only_field_text_differs(old, new) {
                self.changes.fields.push(node);
            } else {
                let damage = damage(old, new);
                if damage != Damage::None {
                    self.changes.damaged.push((node.into(), damage));
                }
            }
        }
        if only_transform {
            Reach::TransformHeirs
        } else {
            Reach::Children
        }
    }

    /// Whether the new style of the element `node` changes from its style
    /// `old` in a way that elements anywhere below it follow.
    fn affects_subtree(&self, node: NodeId, old: Option<&ComputedStyle>) -> bool {
        let new = self.styles.get(node, None);
        let font_size = |style: Option<&ComputedStyle>| style.map(|style| style.font_size);
        if Some(node) == self.root && font_size(old) != font_size(new) {
            return true;
        }
        // The animations and transitions below an element start and end with
        // its box.
        let is_hidden = |style: &ComputedStyle| style.display == Display::None;
        old.zip(new)
            .is_some_and(|(old, new)| is_hidden(old) != is_hidden(new))
            && (self.styler.index().has_keyframes() || self.motions.declared)
    }

    /// Styles the scrollbar parts of the element `node`.
    fn style_scrollbars(&mut self, node: NodeId) {
        let bars = self.styler.bar_styles(self.styles, node, self.report);
        let old = self.styles.set_bars(node, bars);
        let new = self.styles.bars(node);
        if old.as_deref() != new {
            let damage = bar_damage(old.as_deref(), new);
            self.changes.damaged.push((node.into(), damage));
        }
    }

    /// Styles the `::before` or `::after` of the element `node`. `refresh`
    /// says whether the element was styled or changed. If not, only the
    /// animations of the pseudo-element move.
    fn style_generated(&mut self, node: NodeId, pseudo: PseudoElement, refresh: bool) {
        let owner = Owner::pseudo_of(node, pseudo);
        if !refresh && !self.motions.has(owner) {
            return;
        }
        let style = self.style_pseudo(owner, refresh, true);
        let old = self.styles.set_pseudo(node, pseudo, style);
        let new = self.styles.get(node, Some(pseudo));
        if let (Some(old), Some(new)) = (&old, new)
            && old.generates()
            && new.generates()
            && old != new
            && only_tables_change(old, new, new.differs_only_in_transform(old))
        {
            self.changes.tables.push(owner);
            return;
        }
        let damage = pseudo_damage(old.as_ref(), new);
        if damage != Damage::None {
            self.changes.damaged.push((owner, damage));
        }
        self.note_pseudo_painting(owner, old.as_ref());
    }

    /// Styles the part `pseudo` of the form control `node`. `refresh` is as
    /// for [`style_generated`](Self::style_generated).
    fn style_control_part(&mut self, node: NodeId, pseudo: PseudoElement, refresh: bool) {
        let owner = Owner::pseudo_of(node, pseudo);
        // As in Chromium, the style of a highlight takes no animations.
        let is_highlight = pseudo == PseudoElement::Selection;
        let style = self.style_pseudo(owner, refresh, !is_highlight);
        let old = self.styles.set_part(node, pseudo, style);
        if is_highlight {
            // The selection is no box. The update of the caret paints it.
            return;
        }
        let new = self.styles.get(node, Some(pseudo));
        if old.as_ref() != new {
            let damage = match (&old, new) {
                (Some(old), Some(new)) => damage(old, new),
                _ => Damage::Boxes,
            };
            let is_in_top_layer = pseudo.is_select_part() && pseudo != PseudoElement::PickerIcon;
            if is_in_top_layer && damage == Damage::Boxes {
                self.changes.top_layer = true;
            } else if pseudo.is_slider_part() {
                // The parts of a slider are no boxes. The slider is laid out
                // again for their sizes, or painted again.
                let damage = damage.min(Damage::Layout);
                self.changes.damaged.push((node.into(), damage));
            } else {
                self.changes.damaged.push((owner, damage));
            }
        }
        self.note_pseudo_painting(owner, old.as_ref());
    }

    /// Notes whether the new style of the pseudo-element `owner`, which had
    /// the style `old`, changes decorations or the painting order.
    fn note_pseudo_painting(&mut self, owner: Owner, old: Option<&ComputedStyle>) {
        let new = self.styles.get(owner.node(), owner.pseudo());
        if let (Some(old), Some(new)) = (old, new) {
            self.changes.decorations |= changes_decorations(old, new);
            self.changes.restacked |= may_restack(old, new);
        }
    }

    /// The new style of the pseudo-element `owner`, or none if it does not
    /// exist. It is only sampled if possible, unless `refresh` is set.
    fn style_pseudo(
        &mut self,
        owner: Owner,
        refresh: bool,
        animates: bool,
    ) -> Option<ComputedStyle> {
        if !refresh
            && animates
            && let Some(style) = self.motions.resample(owner)
        {
            return Some(style);
        }
        match self.styler.cascade(self.styles, owner, self.report) {
            Some(base) if animates => Some(self.animated(owner, base)),
            Some(base) => Some(base),
            None => {
                self.motions.cancel(owner);
                None
            }
        }
    }

    /// The style of `owner` with its animations and transitions, where `base`
    /// is what the cascade gave.
    ///
    /// Once a style has declared a transition, this also notes in the motions
    /// each element that newly gets a box.
    fn animated(&mut self, owner: Owner, base: ComputedStyle) -> ComputedStyle {
        let declares_transition = declares_transition(&base.rare.transitions);
        self.motions.declared |= declares_transition;
        let has_motion = declares_transition
            || declares_animation(&base.rare.animations)
            || self.motions.has(owner);
        if !self.motions.declared && !has_motion {
            return base;
        }
        let node = owner.node();
        // What the box is in, and whether that newly got a box in this pass.
        let around = match owner.pseudo() {
            None => self.dom.parent(node),
            Some(_) => Some(node),
        };
        let around_is_new = around.is_some_and(|around| self.motions.entered.contains(&around));
        let last = self.styles.get(node, owner.pseudo());
        let had_box = match owner.pseudo() {
            None => last.is_some_and(|style| style.display != Display::None),
            Some(_) => last.is_some(),
        };
        let is_new = around_is_new || !had_box;
        let style = if has_motion {
            let box_state = BoxState {
                in_rendered: self.is_rendered(around),
                is_new,
            };
            let context = MotionContext {
                owner,
                styles: self.styles,
                styler: self.styler,
                report: &mut *self.report,
            };
            self.motions.style(context, base, box_state)
        } else {
            base
        };
        if is_new
            && owner.pseudo().is_none()
            && style.display != Display::None
            && self.is_rendered(around)
        {
            self.motions.entered.insert(node);
        }
        style
    }

    /// Whether neither the element `node` nor an ancestor of it has
    /// `display: none`, also not from an animation.
    fn is_rendered(&self, node: Option<NodeId>) -> bool {
        std::iter::successors(node, |&up| self.dom.parent(up)).all(|up| {
            self.styles
                .get(up, None)
                .is_none_or(|style| style.display != Display::None)
        })
    }
}

/// The parts to style of a form control of the kind `kind`.
///
/// A control whose type changed may have shown a placeholder before, so the
/// placeholder is in most lists.
fn control_parts(kind: Option<ControlKind>) -> &'static [PseudoElement] {
    use PseudoElement::{
        Checkmark, Picker, PickerIcon, Placeholder, ProgressBar, ProgressValue, Selection,
        SliderThumb, SliderTrack,
    };
    match kind {
        Some(ControlKind::Progress) => &[ProgressBar, ProgressValue],
        Some(ControlKind::Range) => &[SliderTrack, SliderThumb, Placeholder, Selection],
        Some(ControlKind::Select) => &[Picker, PickerIcon, Placeholder],
        Some(ControlKind::Option) => &[Checkmark, Placeholder],
        Some(_) => &[Placeholder, Selection],
        None => &[],
    }
}
