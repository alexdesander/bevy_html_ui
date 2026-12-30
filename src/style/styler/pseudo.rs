//! Which pseudo-elements exist, and which state flags they match.

use super::{Styler, compute::StyleRequest};
use crate::{
    ControlKind, ElementState, NodeId, Owner,
    css::{
        PseudoElement,
        values::{Appearance, Overflow, ScrollbarWidth},
    },
    layout::{Axis, ScrollbarPart},
    style::{BarStyles, ComputedStyle, Report, Styles, img::is_img},
};

impl Styler<'_> {
    /// Whether a rule names a pseudo-element that is no part of a control.
    pub(in crate::style) fn has_pseudo(&self) -> bool {
        self.index.has_pseudo
    }

    /// The style of `owner`, whatever kind of element or pseudo-element it
    /// is, except for scrollbar parts. It is none for a pseudo-element that
    /// does not exist.
    pub(in crate::style) fn cascade(
        &mut self,
        styles: &Styles,
        owner: Owner,
        report: &mut Report<'_>,
    ) -> Option<ComputedStyle> {
        let node = owner.node();
        match owner.pseudo() {
            None => Some(self.style(styles, node, report)),
            Some(part) if part.is_control_part() => self.part_style(styles, node, part, report),
            Some(pseudo) => self.pseudo_style(styles, node, pseudo, report),
        }
    }

    /// The style of the `::before` or `::after` of the element `node`, if a
    /// rule gives it `content` and the element can hold it.
    ///
    /// The style of the element must be in `styles`.
    pub(super) fn pseudo_style(
        &mut self,
        styles: &Styles,
        node: NodeId,
        pseudo: PseudoElement,
        report: &mut Report<'_>,
    ) -> Option<ComputedStyle> {
        if matches!(self.dom.tag(node), Some("img" | "br")) {
            return None;
        }
        match self.dom.control_kind(node) {
            None | Some(ControlKind::Button | ControlKind::Option | ControlKind::Label) => {}
            // Of the controls without children, only a checkbox or radio
            // without its default look can hold one. It is a plain box then.
            Some(ControlKind::Checkbox | ControlKind::Radio)
                if styles
                    .get(node, None)
                    .is_some_and(|style| style.rare.appearance == Appearance::None) => {}
            Some(_) => return None,
        }
        let request = StyleRequest::new(node, Some(pseudo), ElementState::empty());
        self.style_of(styles, request, report)
    }

    /// The style of the control part `pseudo` of the element `node`, if the
    /// control shows that part.
    ///
    /// The style of the element must be in `styles`.
    fn part_style(
        &mut self,
        styles: &Styles,
        node: NodeId,
        pseudo: PseudoElement,
        report: &mut Report<'_>,
    ) -> Option<ComputedStyle> {
        let element = styles.get(node, None)?;
        let states = self.dom.state(node);
        let is_shown = match pseudo {
            PseudoElement::Placeholder => states.contains(ElementState::PLACEHOLDER_SHOWN),
            PseudoElement::Selection => self
                .dom
                .control_kind(node)
                .is_some_and(ControlKind::is_text),
            PseudoElement::Picker => states.contains(ElementState::OPEN),
            PseudoElement::Checkmark => self.dom.open_select_of(node).is_some(),
            PseudoElement::PickerIcon => element.rare.appearance == Appearance::BaseSelect,
            // The parts of a progress bar and of a slider replace the default
            // look.
            _ => element.rare.appearance == Appearance::None,
        };
        if !is_shown {
            return None;
        }
        let states = self.states_of(node, Some(pseudo));
        let request = StyleRequest::new(node, Some(pseudo), states);
        self.style_of(styles, request, report)
    }

    /// The state flags that the pseudo-element `pseudo` of the element `node`
    /// matches.
    ///
    /// A part of a slider has its own `:hover` and `:active`. Other control
    /// parts have those of the control. All other pseudo-elements have none.
    /// For scrollbar parts, see [`bar_styles`](Self::bar_styles).
    pub(super) fn states_of(&self, node: NodeId, pseudo: Option<PseudoElement>) -> ElementState {
        match pseudo {
            Some(slider @ (PseudoElement::SliderTrack | PseudoElement::SliderThumb)) => self
                .sliders
                .and_then(|sliders| sliders.get(&node))
                .map_or(ElementState::empty(), |part| part.states(slider)),
            Some(pseudo) if pseudo.is_control_part() => {
                let states = self.dom.state(node);
                [ElementState::HOVER, ElementState::ACTIVE]
                    .into_iter()
                    .filter(|&flag| states.contains(flag))
                    .fold(ElementState::empty(), |all, flag| all | flag)
            }
            _ => ElementState::empty(),
        }
    }

    /// Which part of the scrollbars of the element `node` is hovered and
    /// which is active.
    pub(super) fn scrollbar_part(&self, node: NodeId) -> ScrollbarPart {
        self.parts
            .and_then(|parts| parts.get(&node))
            .copied()
            .unwrap_or_default()
    }

    /// The styles of the scrollbar parts of the element `node`, if it is a
    /// scroll container with styled scrollbars.
    ///
    /// The root element keeps the styles of the viewport's scrollbars. As in
    /// Chromium (recorded), those are the styles of the body's parts if the
    /// body has styled scrollbars, and else those of the root element's
    /// parts. Neither has to scroll.
    ///
    /// The style of the element must be in `styles`.
    pub(in crate::style) fn bar_styles(
        &mut self,
        styles: &Styles,
        node: NodeId,
        report: &mut Report<'_>,
    ) -> Option<BarStyles> {
        let active = self.scrollbar_part(node);
        if Some(node) == self.dom.document_element() {
            let body = self.dom.body();
            let body = body.filter(|&body| self.dom.parent(body) == Some(node));
            let mut sources = body.into_iter().chain([node]);
            return sources.find_map(|source| self.bars_of(styles, source, active, report));
        }
        let style = styles.get(node, None)?;
        let scrolls = [style.overflow_x, style.overflow_y]
            .iter()
            .any(|&overflow| matches!(overflow, Overflow::Auto | Overflow::Scroll));
        if !scrolls {
            return None;
        }
        self.bars_of(styles, node, active, report)
    }

    /// The styles of the scrollbar parts of the element `node`, whether or
    /// not it scrolls, with the states of `active`.
    ///
    /// It has them if a `::-webkit-scrollbar` rule matches it and its
    /// `scrollbar-width` is `auto`. Chromium ignores the rules otherwise.
    fn bars_of(
        &mut self,
        styles: &Styles,
        node: NodeId,
        active: ScrollbarPart,
        report: &mut Report<'_>,
    ) -> Option<BarStyles> {
        let style = styles.get(node, None)?;
        if style.scrollbar_width != ScrollbarWidth::Auto || is_img(self.dom, node) {
            return None;
        }
        let mut part = |axis: Option<Axis>, pseudo: PseudoElement| {
            let states = active.states(axis, pseudo);
            let request = StyleRequest::new(node, Some(pseudo), states);
            self.style_of(styles, request, report)
        };
        let mut bar = |axis: Axis| -> Option<[ComputedStyle; 3]> {
            let [bar, track, thumb] = [
                PseudoElement::Scrollbar,
                PseudoElement::ScrollbarTrack,
                PseudoElement::ScrollbarThumb,
            ]
            .map(|pseudo| part(Some(axis), pseudo));
            Some([bar?, track?, thumb?])
        };
        let axes = [bar(Axis::Horizontal)?, bar(Axis::Vertical)?];
        let corner = part(None, PseudoElement::ScrollbarCorner)?;
        Some(BarStyles { axes, corner })
    }
}
