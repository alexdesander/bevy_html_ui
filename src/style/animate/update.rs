//! Bringing the motion of an element in line with a new style: which
//! animations and transitions start, go on and stop.

use super::{
    Motion, Motions,
    animation::{Animation, declares_animation},
    apply_at,
    track::Tracks,
    transition::{self, StyleChange, Transition, Update, declares_transition, keeps_box},
};
use crate::{
    NodeId, Owner,
    css::{
        KeyframesRule,
        motion::{AnimationSpec, Easing},
        values::Display,
    },
    limits::MAX_ANIMATIONS,
    style::{ComputedStyle, Report, StyleOrigin, Styler, Styles, index::RuleIndex},
};

/// The element or pseudo-element whose motion is updated, and what it takes
/// to compute more of its styles.
pub(in crate::style) struct MotionContext<'c, 's> {
    pub(in crate::style) owner: Owner,
    pub(in crate::style) styles: &'c Styles,
    /// The styler that just gave the style of `owner`.
    pub(in crate::style) styler: &'c mut Styler<'s>,
    pub(in crate::style) report: &'c mut Report<'c>,
}

/// What surrounds the box of an element or pseudo-element.
#[derive(Clone, Copy)]
pub(in crate::style) struct BoxState {
    /// Whether no element around it has `display: none`.
    pub(in crate::style) in_rendered: bool,
    /// Whether it newly gets a box. Transitions then start only from its
    /// `@starting-style`.
    pub(in crate::style) is_new: bool,
}

/// What an element ran before its new style.
#[derive(Default)]
struct Previous {
    animations: Vec<Animation>,
    transitions: Vec<Transition>,
    /// The transitions that ended since its last sample. The new style does
    /// not start them again.
    completed: Vec<Transition>,
    /// Its last style, brought to the pass's time. It is none if the element
    /// was not rendered.
    style: Option<ComputedStyle>,
}

/// An animation of the new style, with the keyframes it runs.
struct DeclaredAnimation<'s> {
    animation: Animation,
    rule: &'s KeyframesRule,
    source: StyleOrigin,
}

impl Motions {
    /// The animated style of an element or pseudo-element, to which the
    /// cascade just gave the style `base`.
    ///
    /// Its animations and transitions are brought in line with `base` first.
    /// Nothing runs under `display: none`. As Chromium styles such elements:
    ///
    /// - An element under an ancestor with `display: none` shows its
    ///   animations at their start.
    /// - An element that has `display: none` itself, and a pseudo-element of
    ///   an element that is not rendered, show no animations.
    /// - An element that gets `display: none` keeps its box while a
    ///   transition of `display` with `allow-discrete` runs.
    pub(in crate::style) fn style(
        &mut self,
        mut context: MotionContext<'_, '_>,
        base: ComputedStyle,
        box_state: BoxState,
    ) -> ComputedStyle {
        let owner = context.owner;
        // Chromium would not have styled the element again if the cascade
        // gives what it gave before, so its transitions stay as they are.
        let is_same = !box_state.is_new && self.last_base(&context) == Some(&base);
        let mut previous = self.take_previous(&context, box_state);
        let is_leaving = base.display == Display::None
            && previous
                .style
                .as_ref()
                .is_some_and(|style| style.display != Display::None)
            && keeps_box(&base.rare.transitions);
        let has_box = base.display != Display::None || is_leaving;
        let runs = box_state.in_rendered && has_box;
        if !runs {
            let animations = std::mem::take(&mut previous.animations);
            let transitions = std::mem::take(&mut previous.transitions);
            self.queue_cancelled(owner, animations, transitions);
            let shows_start =
                has_box && owner.pseudo().is_none() && declares_animation(&base.rare.animations);
            if !shows_start {
                return base;
            }
        }

        let important = context.styler.important.clone();
        let old = std::mem::take(&mut previous.animations);
        let index = context.styler.index();
        let mut declared = self.match_animations(owner, &base.rare.animations, index, old, runs);
        let base = context.compute_keyframes(base, &mut declared, self.now);
        let mut motion = Motion {
            animations: declared.into_iter().map(|new| new.animation).collect(),
            transitions: Vec::new(),
            base,
            important,
            finish: context.styler.finish_context(context.styles, owner),
        };
        if !runs {
            // The animations have not been sampled, so this is their start.
            return apply_at(&motion.base, &motion, self.now);
        }
        let style = if motion.animations.is_empty() {
            motion.base.clone()
        } else {
            self.sample(owner, &mut motion)
        };
        let update = if is_same {
            Update {
                running: previous.transitions,
                ..Update::default()
            }
        } else {
            self.change_transitions(&mut context, &motion, &style, previous, box_state.is_new)
        };
        self.run_transitions(owner, motion, style, update)
    }

    /// The style that the cascade gave the last time.
    fn last_base<'m>(&'m self, context: &'m MotionContext<'_, '_>) -> Option<&'m ComputedStyle> {
        match self.by_owner.get(&context.owner) {
            Some(motion) => Some(&motion.base),
            None => context.last_style(),
        }
    }

    /// Takes out the motion of the element, sampled at the pass's time.
    fn take_previous(&mut self, context: &MotionContext<'_, '_>, box_state: BoxState) -> Previous {
        let was_rendered = box_state.in_rendered && !box_state.is_new;
        let Some(mut motion) = self.by_owner.remove(&context.owner) else {
            return Previous {
                style: context.last_style().filter(|_| was_rendered).cloned(),
                ..Previous::default()
            };
        };
        let completed = self.advance_transitions(context.owner, &mut motion);
        let style = was_rendered.then(|| apply_at(&motion.base, &motion, self.now));
        self.running -= motion.len();
        Previous {
            animations: motion.animations,
            transitions: motion.transitions,
            completed,
            style,
        }
    }

    /// The animations that `specs` declare, in their order. They continue
    /// those of `old` with the same name, and the rest of `old` is cancelled.
    ///
    /// If the animations run, new ones start only while the document runs
    /// fewer than [`MAX_ANIMATIONS`].
    fn match_animations<'s>(
        &mut self,
        owner: Owner,
        specs: &[AnimationSpec],
        index: &'s RuleIndex,
        old: Vec<Animation>,
        runs: bool,
    ) -> Vec<DeclaredAnimation<'s>> {
        let mut old: Vec<Option<Animation>> = old.into_iter().map(Some).collect();
        let mut declared = Vec::new();
        for (position, spec) in specs.iter().enumerate() {
            let Some(name) = &spec.name else {
                continue;
            };
            let Some((rule, source)) = index.keyframes_in(name) else {
                continue;
            };
            let continued = old
                .iter_mut()
                .find(|slot| slot.as_ref().is_some_and(|other| other.name == *name))
                .and_then(Option::take);
            let mut animation = match continued {
                Some(mut animation) => {
                    animation.update(spec, source, self.now);
                    animation
                }
                None if runs && self.running + declared.len() >= MAX_ANIMATIONS => {
                    self.left_out = true;
                    continue;
                }
                None => Animation::new(name.clone(), spec, source, self.now),
            };
            animation.position = position;
            declared.push(DeclaredAnimation {
                animation,
                rule,
                source,
            });
        }
        for animation in old.into_iter().flatten() {
            animation.cancel(owner, self.now, &mut self.events);
        }
        if runs {
            self.running += declared.len();
        }
        declared
    }

    /// What the change to the style `style`, which has the animations of
    /// `motion` but no transitions, does to the transitions of the element.
    fn change_transitions(
        &mut self,
        context: &mut MotionContext<'_, '_>,
        motion: &Motion,
        style: &ComputedStyle,
        previous: Previous,
        is_new: bool,
    ) -> Update {
        let specs = &motion.base.rare.transitions;
        let declares = declares_transition(specs);
        let unanimated = if declares && previous.style.is_some() {
            self.after_change_style(context, motion)
        } else {
            None
        };
        let after = unanimated.as_ref().unwrap_or(style);
        let before = if is_new && declares {
            // As in Chromium, with the element's own animations.
            context
                .starting_style()
                .map(|base| apply_at(&base, motion, self.now))
        } else {
            previous.style
        };
        let Some(before) = before else {
            return Update {
                cancelled: previous.transitions,
                ..Update::default()
            };
        };
        transition::update(
            previous.transitions,
            &StyleChange {
                before: &before,
                after,
                specs,
                now: self.now,
                generation: self.generation,
                room: MAX_ANIMATIONS.saturating_sub(self.running),
                completed: &previous.completed,
            },
        )
    }

    /// The after-change style of the element if it is not the style that the
    /// element has: with the animations of `motion`, but inheriting from the
    /// style that the parent has without the motions of it and its ancestors,
    /// as in Chromium.
    fn after_change_style(
        &mut self,
        context: &mut MotionContext<'_, '_>,
        motion: &Motion,
    ) -> Option<ComputedStyle> {
        let parent = context.inherits_from()?;
        let parent = self.style_without_motions(parent, context)?;
        let base = context.style_under(context.owner, &parent)?;
        Some(apply_at(&base, motion, self.now))
    }

    /// The style of the element `node` without the motions of it and its
    /// ancestors, or none if that is the style it has.
    ///
    /// From the topmost element with a motion on down, each element is styled
    /// again under the one above.
    fn style_without_motions(
        &mut self,
        node: NodeId,
        context: &mut MotionContext<'_, '_>,
    ) -> Option<ComputedStyle> {
        if let Some(found) = self.unanimated.get(&node) {
            return found.clone();
        }
        let dom = context.styler.dom();
        let unknown: Vec<NodeId> = std::iter::successors(Some(node), |&up| dom.parent(up))
            .take_while(|up| !self.unanimated.contains_key(up))
            .collect();
        let mut above = unknown
            .last()
            .and_then(|&top| dom.parent(top))
            .and_then(|parent| self.unanimated.get(&parent).cloned().flatten());
        for &node in unknown.iter().rev() {
            above = match above {
                Some(parent) => context.style_under(node.into(), &parent),
                None => self
                    .by_owner
                    .get(&node.into())
                    .map(|motion| motion.base.clone()),
            };
            self.unanimated.insert(node, above.clone());
        }
        above
    }

    /// Runs the transitions of `update` and stores `motion` with them.
    /// `style` is the style without them. Returns the style with them.
    fn run_transitions(
        &mut self,
        owner: Owner,
        mut motion: Motion,
        style: ComputedStyle,
        update: Update,
    ) -> ComputedStyle {
        self.left_out |= update.left_out;
        self.queue_cancelled(owner, Vec::new(), update.cancelled);
        if update.running.is_empty() {
            self.keep(owner, motion);
            return style;
        }
        self.running += update.running.len();
        motion.transitions = update.running;
        if motion.animations.is_empty() {
            // With animations, this pass has counted a sample already.
            self.sampled += 1;
        }
        self.advance_transitions(owner, &mut motion);
        let style = apply_at(&motion.base, &motion, self.now);
        self.keep(owner, motion);
        style
    }
}

impl<'c> MotionContext<'c, '_> {
    /// The style that the element has from the last styling.
    fn last_style(&self) -> Option<&'c ComputedStyle> {
        self.styles.get(self.owner.node(), self.owner.pseudo())
    }

    /// The element whose style `owner` inherits from.
    fn inherits_from(&self) -> Option<NodeId> {
        let node = self.owner.node();
        match self.owner.pseudo() {
            None => self.styler.dom().parent(node),
            Some(_) => Some(node),
        }
    }

    fn starting_style(&mut self) -> Option<ComputedStyle> {
        self.styler
            .starting_style(self.styles, self.owner, self.report)
    }

    fn style_under(&mut self, owner: Owner, parent: &ComputedStyle) -> Option<ComputedStyle> {
        self.styler
            .style_under(self.styles, owner, parent, self.report)
    }

    /// Computes the keyframes of `declared` on the element, and returns the
    /// style that the cascade gives it at the clock time `now`.
    ///
    /// This is `base`, unless an animation moves a custom property. Then the
    /// cascade runs again, so that the `var()`s take the animated value.
    fn compute_keyframes(
        &mut self,
        base: ComputedStyle,
        declared: &mut [DeclaredAnimation<'_>],
        now: f64,
    ) -> ComputedStyle {
        if declared.is_empty() {
            return base;
        }
        let specs = base.rare.animations.clone();
        self.compute_tracks(&base, &specs, declared);
        let mut overrides = Vec::new();
        for new in &*declared {
            new.animation.add_custom_overrides(now, &mut overrides);
        }
        if overrides.is_empty() {
            return base;
        }
        self.styler.custom_overrides = overrides;
        let again = self.styler.cascade(self.styles, self.owner, self.report);
        self.styler.custom_overrides.clear();
        let Some(again) = again else {
            return base;
        };
        self.compute_tracks(&again, &specs, declared);
        again
    }

    /// Computes the tracks of `declared`, whose entries of `specs` they are,
    /// on the style `base`.
    fn compute_tracks(
        &mut self,
        base: &ComputedStyle,
        specs: &[AnimationSpec],
        declared: &mut [DeclaredAnimation<'_>],
    ) {
        let parent = self.inherits_from();
        let inherited_easing = parent
            .and_then(|parent| self.styles.get(parent, None))
            .and_then(|parent| parent.rare.animation_timing_function.first().cloned())
            .unwrap_or(Easing::Ease);
        for new in declared {
            let easing = &specs[new.animation.position].easing;
            new.animation.tracks = Tracks::new(new.rule, easing, &inherited_easing, |block| {
                self.styler.keyframe_style(
                    self.styles,
                    self.owner,
                    base,
                    block,
                    new.source,
                    self.report,
                )
            });
        }
    }
}
