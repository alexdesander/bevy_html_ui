//! Computing one style from start to end.

use super::{
    Styler,
    cascade::Longhands,
    controls::{add_base_select, apply_control_look, img_sizes, part_width},
    declarations::DeclarationApplier,
    parent_style,
};
use crate::{
    Dom, Location, NodeId, Owner,
    css::{
        DeclarationBlock, PropertyId, PropertyValue, PseudoElement,
        values::{LengthPercentage, LengthPercentageAuto},
    },
    dom::ElementState,
    style::{
        ComputedStyle, Report, StyleOrigin, Styles,
        computed::{MEDIUM_FONT_SIZE, Units},
        img::{Img, is_img},
        variables::compute_custom,
    },
};

/// Which style to compute, and how.
#[derive(Clone, Copy)]
pub(super) struct StyleRequest<'r> {
    pub(super) node: NodeId,
    /// The pseudo-element of `node`, or none for the element itself.
    pub(super) pseudo: Option<PseudoElement>,
    /// The state flags of the pseudo-element. Those of the element are in the
    /// tree.
    pub(super) states: ElementState,
    /// Whether the `@starting-style` rules apply too.
    pub(super) starting: bool,
    /// The style to inherit from. If it is none, the parent's style in the
    /// document is taken.
    pub(super) parent: Option<&'r ComputedStyle>,
}

impl StyleRequest<'_> {
    pub(super) fn new(
        node: NodeId,
        pseudo: Option<PseudoElement>,
        states: ElementState,
    ) -> StyleRequest<'static> {
        StyleRequest {
            node,
            pseudo,
            states,
            starting: false,
            parent: None,
        }
    }
}

impl Styler<'_> {
    /// The style of the element `node`. The style of its parent must be in
    /// `styles`.
    pub(crate) fn style(
        &mut self,
        styles: &Styles,
        node: NodeId,
        report: &mut Report<'_>,
    ) -> ComputedStyle {
        let request = StyleRequest::new(node, None, ElementState::empty());
        self.style_of(styles, request, report)
            .unwrap_or_else(|| ComputedStyle::initial().clone())
    }

    /// The starting style of `owner`: its style with the `@starting-style`
    /// rules added. It is none if none of these rules match.
    pub(in crate::style) fn starting_style(
        &mut self,
        styles: &Styles,
        owner: Owner,
        report: &mut Report<'_>,
    ) -> Option<ComputedStyle> {
        self.index.starting_style()?;
        let request = StyleRequest {
            starting: true,
            ..self.request_for(owner)
        };
        let style = self.style_aside(styles, request, report);
        style.filter(|_| self.starting_matched)
    }

    /// The style of `owner` if it inherited from `parent` instead of the
    /// style that its parent has.
    pub(in crate::style) fn style_under(
        &mut self,
        styles: &Styles,
        owner: Owner,
        parent: &ComputedStyle,
        report: &mut Report<'_>,
    ) -> Option<ComputedStyle> {
        let request = StyleRequest {
            parent: Some(parent),
            ..self.request_for(owner)
        };
        self.style_aside(styles, request, report)
    }

    fn request_for(&self, owner: Owner) -> StyleRequest<'static> {
        let (node, pseudo) = (owner.node(), owner.pseudo());
        StyleRequest::new(node, pseudo, self.states_of(node, pseudo))
    }

    /// Computes a style that the element does not get, and leaves what the
    /// pass knows about the element's own style as it was.
    fn style_aside(
        &mut self,
        styles: &Styles,
        request: StyleRequest<'_>,
        report: &mut Report<'_>,
    ) -> Option<ComputedStyle> {
        let (important, root_font_size) = (self.important.clone(), self.root_font_size);
        let style = self.style_of(styles, request, report);
        self.important = important;
        self.root_font_size = root_font_size;
        style
    }

    /// The style that `request` asks for.
    ///
    /// It is none for a pseudo-element that does not exist: `::before` and
    /// `::after` without `content`, and `::-webkit-scrollbar` and
    /// `::selection` that no rule matches.
    pub(super) fn style_of(
        &mut self,
        styles: &Styles,
        request: StyleRequest<'_>,
        report: &mut Report<'_>,
    ) -> Option<ComputedStyle> {
        let StyleRequest { node, pseudo, .. } = request;
        let dom = self.dom;

        let any_rule = self.match_rules(&request);
        if self.candidates.is_empty() && pseudo.is_some_and(needs_rule) {
            return None;
        }
        self.collect_blocks(&request);
        let mut longhands = Longhands::none();
        longhands.choose(&self.blocks, &mut self.custom, &mut self.important);
        match pseudo {
            None => add_base_select(&mut longhands, dom, styles, node),
            Some(pseudo) if !exists(pseudo, any_rule, &longhands) => return None,
            Some(_) => {}
        }

        let parent = match request.parent {
            Some(parent) => parent,
            None => parent_style(dom, styles, node, pseudo),
        };
        let mut style = ComputedStyle::inherit(parent);
        if pseudo.is_none() {
            apply_lang(&mut style, dom, node, report);
        }
        self.apply_custom_properties(&mut style, parent, pseudo, report);
        let is_root = self.is_root(node, pseudo);
        let mut applier = DeclarationApplier {
            style: &mut style,
            parent,
            units: self.units(is_root),
            budget: &mut self.budget,
            report: &mut *report,
            substitutions: &mut self.substitutions,
            index: self.index,
        };
        applier.apply_all(&longhands, is_root);
        let units = applier.units;
        if is_root {
            self.root_font_size = style.font_size;
        }

        if let Some(pseudo) = pseudo
            && let Some(width) = part_width(dom, node, pseudo, &longhands, style.font_size)
        {
            apply_size(&mut style, &PropertyId::Width, width, parent, &units);
        }
        if pseudo.is_none() {
            apply_control_look(&mut style, dom, node, &longhands);
            if is_img(dom, node) {
                for (property, size) in img_sizes(dom, node, &longhands) {
                    apply_size(&mut style, &property, size, parent, &units);
                }
                style.set_img(Img::of(dom, node, self.sources));
            }
        }
        style.finish(parent, is_root);
        style.finish_content(pseudo.is_some());
        self.styled += 1;
        Some(style)
    }

    /// Sets the custom properties of `style` from the declarations in
    /// `custom` and from the values that animations give.
    fn apply_custom_properties(
        &mut self,
        style: &mut ComputedStyle,
        parent: &ComputedStyle,
        pseudo: Option<PseudoElement>,
        report: &mut Report<'_>,
    ) {
        // The values of animations do not reach the parts of controls and
        // scrollbars.
        let is_part =
            pseudo.is_some_and(|pseudo| pseudo.is_scrollbar() || pseudo.is_control_part());
        let overrides = if is_part {
            &[]
        } else {
            &self.custom_overrides[..]
        };
        let declared = self.custom.with_overrides(overrides);
        style.custom = compute_custom(&parent.custom, &declared, &mut self.budget, report);
    }

    /// The units of an element's lengths. On the root element, `rem` is the
    /// initial font size until its own is set.
    fn units(&self, is_root: bool) -> Units {
        Units {
            em: 0.0,
            rem: if is_root {
                MEDIUM_FONT_SIZE
            } else {
                self.root_font_size
            },
            viewport_width: self.viewport.width,
            viewport_height: self.viewport.height,
            scale: self.viewport.scale,
        }
    }

    /// The style of a keyframe of an animation of `owner`: `base`, the style
    /// of `owner`, with the declarations of `block` applied on top. The block
    /// is in `source`.
    pub(in crate::style) fn keyframe_style(
        &mut self,
        styles: &Styles,
        owner: Owner,
        base: &ComputedStyle,
        block: &DeclarationBlock,
        source: StyleOrigin,
        report: &mut Report<'_>,
    ) -> ComputedStyle {
        let (node, pseudo) = (owner.node(), owner.pseudo());
        let parent = parent_style(self.dom, styles, node, pseudo);
        let is_root = self.is_root(node, pseudo);
        let mut style = base.clone();
        let mut applier = DeclarationApplier {
            style: &mut style,
            parent,
            units: self.units(is_root),
            budget: &mut self.budget,
            report: &mut *report,
            substitutions: &mut self.substitutions,
            index: self.index,
        };
        applier.apply_keyframe(block, source);
        style.finish(parent, is_root);
        style
    }
}

/// Whether `pseudo` can only exist if a rule matches it.
fn needs_rule(pseudo: PseudoElement) -> bool {
    matches!(
        pseudo,
        PseudoElement::Before | PseudoElement::After | PseudoElement::Scrollbar
    )
}

/// Whether `pseudo` exists, given the declarations of its rules. `any_rule`
/// says whether a rule matches it in some state.
fn exists(pseudo: PseudoElement, any_rule: bool, longhands: &Longhands<'_>) -> bool {
    match pseudo {
        PseudoElement::Before | PseudoElement::After => {
            longhands.get(&PropertyId::Content).is_some()
        }
        PseudoElement::Scrollbar | PseudoElement::Selection => any_rule,
        _ => true,
    }
}

/// Sets the language from the `lang` attribute of the element `node`, if it
/// has one. An empty one stands for the active language.
fn apply_lang(style: &mut ComputedStyle, dom: &Dom, node: NodeId, report: &mut Report<'_>) {
    let Some(tag) = dom.attribute(node, "lang") else {
        return;
    };
    if tag.is_empty() {
        style.lang = None;
        return;
    }
    match tag.parse() {
        Ok(language) => style.lang = Some(language),
        Err(error) => report(
            StyleOrigin::Document,
            Location::START,
            format!("invalid `lang` attribute: {error}"),
        ),
    }
}

/// Sets `property`, which is `width` or `height`, to `size`.
fn apply_size(
    style: &mut ComputedStyle,
    property: &PropertyId,
    size: LengthPercentage,
    parent: &ComputedStyle,
    units: &Units,
) {
    let size = LengthPercentageAuto::LengthPercentage(size);
    let size = PropertyValue::LengthPercentageAuto(size);
    style.apply(property, &size, parent, units);
}
