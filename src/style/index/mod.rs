//! The rules of the default stylesheet and of a document's sheets, in cascade
//! order.
//!
//! The selectors are filed by an id, class or tag that they need, so that an
//! element is only tested against selectors that can match it. `build.rs`
//! makes the index from the sheets.

mod build;
#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use smol_str::SmolStr;

use super::{Origin, StyleOrigin};
use crate::{
    Dom, ElementState, ImageBase, Location, NodeId, Viewport,
    css::{
        Bucket, CompoundPosition, DeclarationBlock, Declared, KeyframesRule, MediaQueryList,
        PseudoElement, SelectorFeatures, SelectorList, StatePositions,
    },
};

/// The rules a document is styled with.
#[derive(Default)]
pub(crate) struct RuleIndex {
    /// The style rules in cascade order.
    pub(crate) rules: Vec<IndexedRule>,
    /// The selectors that match elements.
    elements: SelectorFile,
    /// The selectors that match each pseudo-element.
    pseudo: [SelectorFile; PseudoElement::ALL.len()],
    /// Whether a selector names a pseudo-element that is no part of a
    /// control.
    pub(crate) has_pseudo: bool,

    /// The `@media` rules and import conditions around the rules. Parents
    /// come before their children.
    conditions: Vec<Condition>,
    /// Whether each condition matches the viewport of the last
    /// [`activate`](Self::activate).
    active: Vec<bool>,

    /// The `@keyframes` rules in cascade order.
    keyframes: Vec<IndexedKeyframes>,
    /// The positions in `keyframes` of the rules of each name.
    keyframes_by_name: HashMap<SmolStr, Vec<u32>>,
    /// The first `@keyframes` rule that is left out because there are more
    /// than [`MAX_KEYFRAMES_RULES`](crate::limits::MAX_KEYFRAMES_RULES).
    pub(crate) keyframes_left_out: Option<(StyleOrigin, Location)>,

    /// A second index that holds the `@starting-style` rules, if there are
    /// any.
    starting_style: Option<Box<RuleIndex>>,
    /// Whether this is such a second index.
    within_starting_style: bool,
    /// In such a second index, for each of its rules, how many rules of the
    /// main index come before it in source order.
    pub(crate) after: Vec<u32>,

    /// What the URLs in each sheet are relative to.
    bases: Vec<ImageBase>,
    /// What the selectors of all rules together depend on.
    pub(crate) features: SelectorFeatures,
    /// The attributes that selectors test, in lowercase.
    pub(crate) attributes: HashSet<SmolStr>,
    /// The state flags that selectors test, by the position of the compound
    /// that tests them.
    pub(crate) states: StatePositions,
    /// Whether a declaration may hold a viewport unit, once it has been
    /// asked for.
    viewport_units: Option<bool>,
}

/// A style rule and where it comes from.
pub(crate) struct IndexedRule {
    /// The text of the whole sheet, shared by its rules. The debugger shows the
    /// rule from it.
    pub(crate) source: Arc<str>,
    pub(crate) location: Location,
    pub(crate) origin: Origin,
    /// The sheet the rule is in.
    pub(crate) sheet: StyleOrigin,
    pub(crate) selectors: SelectorList,
    pub(crate) declarations: DeclarationBlock,
    /// The index of the condition that the rule applies under, if any.
    condition: Option<u32>,
}

/// A `@keyframes` rule and where it comes from.
struct IndexedKeyframes {
    rule: KeyframesRule,
    sheet: StyleOrigin,
    /// The index of the condition that the rule applies under, if any.
    condition: Option<u32>,
}

/// A media query list, inside of another condition if it has a parent.
struct Condition {
    parent: Option<u32>,
    query: MediaQueryList,
}

/// A selector that may match an element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Candidate {
    /// The index of the rule in [`RuleIndex::rules`].
    pub(crate) rule: u32,
    /// The index of the selector in the rule.
    pub(crate) selector: u32,
    /// The Bloom filter bits that the ancestors of the element must have.
    pub(crate) ancestors: u64,
}

/// Selectors, each filed under one thing that it needs.
#[derive(Default)]
struct SelectorFile {
    ids: HashMap<SmolStr, Vec<Candidate>>,
    classes: HashMap<SmolStr, Vec<Candidate>>,
    types: HashMap<SmolStr, Vec<Candidate>>,
    universal: Vec<Candidate>,
}

impl SelectorFile {
    fn add(&mut self, bucket: Bucket, candidate: Candidate) {
        let list = match bucket {
            Bucket::Id(id) => self.ids.entry(id.into()).or_default(),
            Bucket::Class(class) => self.classes.entry(class.into()).or_default(),
            Bucket::Type(tag) => self.types.entry(tag.into()).or_default(),
            Bucket::Universal => &mut self.universal,
        };
        list.push(candidate);
    }

    /// Appends to `out` the selectors that may match the element `node`.
    fn candidates(&self, dom: &Dom, node: NodeId, out: &mut Vec<Candidate>) {
        if let Some(id) = dom.id(node)
            && let Some(list) = self.ids.get(id)
        {
            out.extend_from_slice(list);
        }
        for class in dom.classes(node) {
            if let Some(list) = self.classes.get(class) {
                out.extend_from_slice(list);
            }
        }
        if let Some(tag) = dom.tag(node)
            && let Some(list) = self.types.get(tag)
        {
            out.extend_from_slice(list);
        }
        out.extend_from_slice(&self.universal);
    }
}

impl RuleIndex {
    /// Decides which conditions match `viewport`, and returns whether a
    /// decision changed.
    pub(crate) fn activate(&mut self, viewport: &Viewport) -> bool {
        let mut changed = false;
        for index in 0..self.conditions.len() {
            let condition = &self.conditions[index];
            // The parent is decided already: it comes before its children.
            let parent = condition
                .parent
                .is_none_or(|parent| self.active[parent as usize]);
            let active = parent && condition.query.matches(viewport);
            changed |= self.active[index] != active;
            self.active[index] = active;
        }
        if let Some(starting) = &mut self.starting_style {
            starting.activate(viewport);
        }
        changed
    }

    fn is_active(&self, condition: Option<u32>) -> bool {
        condition.is_none_or(|condition| self.active[condition as usize])
    }

    /// Whether the rule `rule` applies in the viewport of the last
    /// [`activate`](Self::activate).
    pub(crate) fn applies(&self, rule: u32) -> bool {
        self.is_active(self.rules[rule as usize].condition)
    }

    /// Appends to `out` the selectors that may match the element `node`, or
    /// its pseudo-element `pseudo`.
    pub(crate) fn candidates(
        &self,
        dom: &Dom,
        node: NodeId,
        pseudo: Option<PseudoElement>,
        out: &mut Vec<Candidate>,
    ) {
        match pseudo {
            None => self.elements.candidates(dom, node, out),
            Some(pseudo) => self.pseudo[pseudo as usize].candidates(dom, node, out),
        }
    }

    /// The index of the `@starting-style` rules, if there are any. They give
    /// an element that newly gets a box the style that its transitions start
    /// from.
    pub(crate) fn starting_style(&self) -> Option<&RuleIndex> {
        self.starting_style.as_deref()
    }

    /// Whether the sheets hold a `@keyframes` rule.
    pub(crate) fn has_keyframes(&self) -> bool {
        !self.keyframes.is_empty()
    }

    /// The last `@keyframes` rule named `name` that applies in the viewport
    /// of the last [`activate`](Self::activate), with the sheet it is in.
    pub(crate) fn keyframes_in(&self, name: &str) -> Option<(&KeyframesRule, StyleOrigin)> {
        let positions = self.keyframes_by_name.get(name)?;
        positions.iter().rev().find_map(|&position| {
            let keyframes = &self.keyframes[position as usize];
            self.is_active(keyframes.condition)
                .then_some((&keyframes.rule, keyframes.sheet))
        })
    }

    /// What the URLs of the values in `origin` are relative to.
    pub(super) fn base(&self, origin: StyleOrigin) -> &ImageBase {
        match origin {
            StyleOrigin::Sheet(sheet) => self.bases.get(sheet).unwrap_or(&ImageBase::Document),
            _ => &ImageBase::Document,
        }
    }

    /// Whether a declaration of a rule may hold a viewport unit, also through
    /// a custom property.
    pub(crate) fn viewport_units(&mut self) -> bool {
        let rules = &self.rules;
        *self.viewport_units.get_or_insert_with(|| {
            rules
                .iter()
                .any(|rule| block_uses_viewport(&rule.declarations))
        })
    }

    /// Whether a selector that may match the element `node` or one of its
    /// pseudo-elements depends on the state flags `flags` of the element
    /// `changed`.
    ///
    /// `position` says which compound of the selector tests the flags. For the
    /// subject, `changed` is `node`. For the others, `changed` is an element
    /// that the compound may match. `scratch` is a buffer to reuse.
    pub(crate) fn tests_state(
        &self,
        dom: &Dom,
        node: NodeId,
        changed: NodeId,
        flags: ElementState,
        position: CompoundPosition,
        scratch: &mut Vec<Candidate>,
    ) -> bool {
        if !self.states.at(position).intersects(flags) {
            return false;
        }
        scratch.clear();
        self.elements.candidates(dom, node, scratch);
        for (filed, pseudo) in self.pseudo.iter().zip(PseudoElement::ALL) {
            if self.has_pseudo || pseudo.is_control_part() {
                filed.candidates(dom, node, scratch);
            }
        }
        scratch.iter().any(|candidate| {
            let rule = &self.rules[candidate.rule as usize];
            let selector = &rule.selectors.selectors()[candidate.selector as usize];
            if position == CompoundPosition::Subject {
                selector.state_positions().at(position).intersects(flags)
            } else {
                selector.may_follow_state_of(dom, changed, flags, position)
            }
        })
    }
}

/// Whether one of the declarations of `block` may hold a viewport unit.
fn block_uses_viewport(block: &DeclarationBlock) -> bool {
    block
        .declarations
        .iter()
        .any(|declaration| match &declaration.value {
            Declared::Value(value) => mentions_viewport_units(&value.to_css()),
            Declared::Keyword(_) => false,
            Declared::WithVariables { text, .. } | Declared::Custom { text, .. } => {
                mentions_viewport_units(text)
            }
        })
}

/// Whether the text of a declaration may hold a viewport unit: it holds
/// `vw`, `vh`, `vmin` or `vmax`, in any case. A false alarm only costs a
/// restyle.
pub(crate) fn mentions_viewport_units(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    ["vw", "vh", "vmin", "vmax"]
        .iter()
        .any(|unit| text.contains(unit))
}
