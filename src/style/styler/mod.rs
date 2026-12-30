//! The styling pass: [`Styler`] computes the style of one element or
//! pseudo-element at a time.
//!
//! [`Styler::style_of`] in `compute.rs` takes these steps:
//!
//! 1. `matching.rs` finds the rules whose selectors match and sorts their
//!    declaration blocks by precedence.
//! 2. `cascade.rs` picks the winning declaration of each property.
//! 3. `compute.rs` starts from what the parent's style passes on, and
//!    `declarations.rs` applies the winning declarations to it, with `var()`
//!    substituted.
//! 4. `controls.rs` adds what form controls and `<img>`s bring themselves.
//!
//! `pseudo.rs` decides which pseudo-elements exist and which state flags
//! they match. `ancestors.rs` skips selectors whose ancestors cannot be
//! there. `budget.rs` bounds the work of the whole pass.

mod ancestors;
mod budget;
mod cascade;
mod compute;
mod controls;
mod declarations;
mod matching;
mod pseudo;
#[cfg(test)]
mod tests;

pub(super) use budget::Budget;
pub(crate) use controls::PICKER_ICON_WIDTH;

use std::collections::HashMap;

use super::{
    ComputedStyle, Owner, Report, SourceLocations, StyleOrigin, Styles,
    computed::MEDIUM_FONT_SIZE,
    index::{Candidate, RuleIndex},
    variables::CustomOverride,
};
use crate::{
    Dom, Location, NodeId, Viewport,
    css::{DeclarationBlock, PropertyId, PseudoElement, Specificity},
    layout::{ScrollbarPart, SliderPart},
    limits::MAX_STYLE_STEPS,
};
use ancestors::Ancestors;
use cascade::{Block, CustomWinners};
use declarations::Substitutions;

/// One styling pass over a document, within one [`Budget`].
///
/// Style each element after its parent, because it inherits from the
/// parent's style.
pub(crate) struct Styler<'a> {
    dom: &'a Dom,
    index: &'a RuleIndex,
    /// The parsed `style` attribute of an element.
    attribute: &'a dyn Fn(NodeId) -> Option<&'a DeclarationBlock>,
    viewport: &'a Viewport,
    /// Where the `src` of each `<img>` is.
    sources: &'a SourceLocations,
    root: Option<NodeId>,
    /// The font size of the root element in px, which `rem` follows.
    root_font_size: f32,
    /// By scroll container, which part of its scrollbars is hovered and which
    /// is active.
    pub(crate) parts: Option<&'a HashMap<NodeId, ScrollbarPart>>,
    /// By slider, which of its parts is hovered and which is active.
    pub(crate) sliders: Option<&'a HashMap<NodeId, SliderPart>>,

    budget: Budget,
    /// The number of styles computed.
    pub(crate) styled: u64,
    ancestors: Ancestors,
    substitutions: Substitutions,

    // Buffers of the style being computed, kept to reuse their memory.
    candidates: Vec<Candidate>,
    /// The rules that match, in cascade order, each with its best selector.
    matched: Vec<(Candidate, Specificity)>,
    blocks: Vec<Block<'a>>,
    custom: CustomWinners<'a>,
    /// Whether a `@starting-style` rule applied to the last style computed.
    starting_matched: bool,

    /// The longhands that an `!important` declaration set in the last style
    /// computed. Animations leave them as they are.
    pub(super) important: Vec<PropertyId>,
    /// The values that animations give to custom properties. While they are
    /// set, every style computed takes them.
    pub(super) custom_overrides: Vec<CustomOverride>,
}

impl<'a> Styler<'a> {
    /// A pass over `dom` with the rules of `index`, which must be activated
    /// for `viewport`.
    ///
    /// `attribute` gives the parsed `style` attributes and `sources` where
    /// the `src` of each `<img>` is. Until the pass styles the root element,
    /// `rem` follows its font size in `styles`.
    pub(crate) fn new(
        dom: &'a Dom,
        index: &'a RuleIndex,
        attribute: &'a dyn Fn(NodeId) -> Option<&'a DeclarationBlock>,
        viewport: &'a Viewport,
        sources: &'a SourceLocations,
        styles: &Styles,
    ) -> Styler<'a> {
        let root = dom.document_element();
        let root_font_size = root
            .and_then(|root| styles.get(root, None))
            .map_or(MEDIUM_FONT_SIZE, |style| style.font_size);
        Styler {
            dom,
            index,
            attribute,
            viewport,
            sources,
            root,
            root_font_size,
            parts: None,
            sliders: None,
            budget: Budget::new(),
            styled: 0,
            ancestors: Ancestors::default(),
            substitutions: Substitutions::default(),
            candidates: Vec::new(),
            matched: Vec::new(),
            blocks: Vec::new(),
            custom: CustomWinners::default(),
            starting_matched: false,
            important: Vec::new(),
            custom_overrides: Vec::new(),
        }
    }

    /// The tree that the pass styles.
    pub(super) fn dom(&self) -> &'a Dom {
        self.dom
    }

    /// The rules that the pass styles with.
    pub(super) fn index(&self) -> &'a RuleIndex {
        self.index
    }

    /// Whether the pass ran out of steps.
    pub(crate) fn exhausted(&self) -> bool {
        self.budget.exhausted()
    }

    /// Ends the pass, and reports it if it ran out of steps.
    pub(crate) fn finish(self, report: &mut Report<'_>) {
        if self.budget.exhausted() {
            report(
                StyleOrigin::Document,
                Location::START,
                format!(
                    "styling the document takes more than {MAX_STYLE_STEPS} steps: the remaining \
                     rules, custom properties and lists of layers, shadows, colors or transform \
                     functions are left out and the remaining `var()`s are invalid"
                ),
            );
        }
    }

    /// What an animated style of `owner` needs to be finished again.
    pub(super) fn finish_context(&self, styles: &Styles, owner: Owner) -> FinishContext {
        let (node, pseudo) = (owner.node(), owner.pseudo());
        FinishContext {
            flex_item: parent_style(self.dom, styles, node, pseudo).is_flex_container(),
            root: self.is_root(node, pseudo),
            scale: self.viewport.scale,
        }
    }

    fn is_root(&self, node: NodeId, pseudo: Option<PseudoElement>) -> bool {
        pseudo.is_none() && Some(node) == self.root
    }
}

/// What [`ComputedStyle::finish_boxes`] needs beyond the style itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct FinishContext {
    /// Whether the element or pseudo-element is a flex item.
    pub(super) flex_item: bool,
    /// Whether it is the root element.
    pub(super) root: bool,
    /// Physical pixels per px.
    pub(super) scale: f32,
}

/// The style that the element `node`, or its pseudo-element `pseudo`,
/// inherits from: that of its parent, or that of its element.
fn parent_style<'s>(
    dom: &Dom,
    styles: &'s Styles,
    node: NodeId,
    pseudo: Option<PseudoElement>,
) -> &'s ComputedStyle {
    let parent = match pseudo {
        None => dom.parent(node),
        Some(_) => Some(node),
    };
    parent
        .and_then(|parent| styles.get(parent, None))
        .unwrap_or(ComputedStyle::initial())
}
