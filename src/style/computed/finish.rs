//! What depends on several properties at once, set after all declarations.

use std::sync::Arc;

use super::{ComputedStyle, RareStyle};
use crate::{
    controls::ControlLook,
    css::{
        motion::{self, AnimationSpec, TransitionSpec},
        values::{BorderStyle, Content, Display, Overflow, Position},
    },
    style::img::Img,
};

impl ComputedStyle {
    /// Finishes the style once every declaration is applied: the rules of
    /// [`finish_boxes`](Self::finish_boxes), and the lists of transitions and
    /// animations. `root` says whether it is the style of the root element.
    pub(in crate::style) fn finish(&mut self, parent: &ComputedStyle, root: bool) {
        self.finish_boxes(parent.is_flex_container(), root);
        self.finish_motion();
    }

    /// Applies the rules that tie box properties together:
    ///
    /// - A border without a style has no width.
    /// - `display` is blockified for the root element, for absolutely
    ///   positioned elements and for flex items.
    /// - If `overflow` scrolls along one axis (`hidden`, `auto` or
    ///   `scroll`), `visible` along the other becomes `auto`. `clip` stays,
    ///   as in Chromium.
    ///
    /// The rules apply again to an animated style, which never changes the
    /// lists of transitions and animations.
    pub(in crate::style) fn finish_boxes(&mut self, flex_item: bool, root: bool) {
        let sides = [
            (self.border_top_style, &mut self.border_top_width),
            (self.border_right_style, &mut self.border_right_width),
            (self.border_bottom_style, &mut self.border_bottom_width),
            (self.border_left_style, &mut self.border_left_width),
        ];
        for (style, width) in sides {
            if style == BorderStyle::None {
                *width = 0.0;
            }
        }
        self.was_inline = matches!(
            self.display,
            Display::Inline | Display::InlineBlock | Display::InlineFlex
        );
        if root || flex_item || matches!(self.position, Position::Absolute | Position::Fixed) {
            self.display = match self.display {
                Display::Inline | Display::InlineBlock => Display::Block,
                Display::InlineFlex => Display::Flex,
                display => display,
            };
        }
        let scrolls = |overflow| !matches!(overflow, Overflow::Visible | Overflow::Clip);
        if scrolls(self.overflow_x) || scrolls(self.overflow_y) {
            self.replace_visible_overflow();
        }
    }

    /// Turns `overflow: visible` into `auto` along both axes.
    pub(in crate::style) fn replace_visible_overflow(&mut self) {
        for overflow in [&mut self.overflow_x, &mut self.overflow_y] {
            if *overflow == Overflow::Visible {
                *overflow = Overflow::Auto;
            }
        }
    }

    /// Builds [`RareStyle::transitions`] and [`RareStyle::animations`] from
    /// the lists of the single properties.
    ///
    /// Most styles share the initial lists, which takes only a few pointer
    /// comparisons.
    fn finish_motion(&mut self) {
        let initial = &ComputedStyle::initial().rare;
        if Arc::ptr_eq(&self.rare.0, &initial.0) {
            return;
        }
        let transitions = if self.rare.shares_transition_lists(initial) {
            initial.transitions.clone()
        } else {
            self.rare.transition_specs()
        };
        let animations = if self.rare.shares_animation_lists(initial) {
            initial.animations.clone()
        } else {
            self.rare.animation_specs()
        };
        if self.rare.transitions != transitions {
            Arc::make_mut(&mut self.rare.0).transitions = transitions;
        }
        if self.rare.animations != animations {
            Arc::make_mut(&mut self.rare.0).animations = animations;
        }
    }

    /// Gives `content` its keyword if it holds no text: `none` on a
    /// pseudo-element, `normal` on an element.
    pub(in crate::style) fn finish_content(&mut self, is_pseudo: bool) {
        if self.generated_text().is_none() {
            let keyword = if is_pseudo {
                Content::None
            } else {
                Content::Normal
            };
            set_rare!(self.content, &keyword, keyword);
        }
    }

    /// Takes away the text that a pseudo-element with this style generates.
    pub(in crate::style) fn generate_nothing(&mut self) {
        set_rare!(self.content, &Content::None, Content::None);
    }

    /// Sets what a form control shows.
    pub(in crate::style) fn set_control(&mut self, control: ControlLook) {
        if self.rare.control.as_ref() != Some(&control) {
            Arc::make_mut(&mut self.rare.0).control = Some(control);
        }
    }

    /// Sets what the attributes of an `<img>` say.
    pub(in crate::style) fn set_img(&mut self, img: Img) {
        Arc::make_mut(&mut self.rare.0).img = Some(img);
    }
}

impl RareStyle {
    /// The transitions that the `transition-*` lists describe.
    pub(super) fn transition_specs(&self) -> Arc<[TransitionSpec]> {
        motion::transitions(
            &self.transition_property,
            &self.transition_duration,
            &self.transition_timing_function,
            &self.transition_delay,
            &self.transition_behavior,
        )
    }

    /// The animations that the `animation-*` lists describe.
    pub(super) fn animation_specs(&self) -> Arc<[AnimationSpec]> {
        motion::animations(motion::AnimationListsRef {
            names: &self.animation_name,
            durations: &self.animation_duration,
            easings: &self.animation_timing_function,
            delays: &self.animation_delay,
            iterations: &self.animation_iteration_count,
            directions: &self.animation_direction,
            fills: &self.animation_fill_mode,
            play_states: &self.animation_play_state,
        })
    }

    /// Whether the `transition-*` lists are the same allocations as those of
    /// `other`.
    fn shares_transition_lists(&self, other: &RareStyle) -> bool {
        Arc::ptr_eq(&self.transition_property, &other.transition_property)
            && Arc::ptr_eq(&self.transition_duration, &other.transition_duration)
            && Arc::ptr_eq(
                &self.transition_timing_function,
                &other.transition_timing_function,
            )
            && Arc::ptr_eq(&self.transition_delay, &other.transition_delay)
            && Arc::ptr_eq(&self.transition_behavior, &other.transition_behavior)
    }

    /// Whether the `animation-*` lists are the same allocations as those of
    /// `other`.
    fn shares_animation_lists(&self, other: &RareStyle) -> bool {
        Arc::ptr_eq(&self.animation_name, &other.animation_name)
            && Arc::ptr_eq(&self.animation_duration, &other.animation_duration)
            && Arc::ptr_eq(
                &self.animation_timing_function,
                &other.animation_timing_function,
            )
            && Arc::ptr_eq(&self.animation_delay, &other.animation_delay)
            && Arc::ptr_eq(
                &self.animation_iteration_count,
                &other.animation_iteration_count,
            )
            && Arc::ptr_eq(&self.animation_direction, &other.animation_direction)
            && Arc::ptr_eq(&self.animation_fill_mode, &other.animation_fill_mode)
            && Arc::ptr_eq(&self.animation_play_state, &other.animation_play_state)
    }
}
