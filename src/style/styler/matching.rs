//! Which rules apply to an element, in cascade order.

use std::cmp::Reverse;

use super::{Styler, cascade::Block, compute::StyleRequest};
use crate::{
    NodeId, PseudoElement, Specificity,
    layout::Axis,
    style::{
        Origin, StyleOrigin,
        index::{Candidate, IndexedRule, RuleIndex},
    },
};

/// A `@starting-style` rule that matches: its number in the index of these
/// rules, and the specificity of its best selector.
type StartingMatch = (u32, Specificity);

impl<'a> Styler<'a> {
    /// The rules that match the element `node`, or its pseudo-element
    /// `pseudo`, in cascade order. Each rule comes once, with its most
    /// specific selector.
    pub(crate) fn matches(
        &mut self,
        node: NodeId,
        pseudo: Option<PseudoElement>,
    ) -> &[(Candidate, Specificity)] {
        let states = match pseudo {
            Some(part) if part.is_scrollbar() => {
                let axis = (part != PseudoElement::ScrollbarCorner).then_some(Axis::Vertical);
                self.scrollbar_part(node).states(axis, part)
            }
            _ => self.states_of(node, pseudo),
        };
        self.match_rules(&StyleRequest::new(node, pseudo, states));
        &self.matched
    }

    /// Fills `matched` with the rules that match `request`, and returns
    /// whether any rule would match it in some state of the pseudo-element.
    pub(super) fn match_rules(&mut self, request: &StyleRequest<'_>) -> bool {
        let (dom, index, node) = (self.dom, self.index, request.node);
        self.candidates.clear();
        index.candidates(dom, node, request.pseudo, &mut self.candidates);
        self.matched.clear();
        let mut any = false;
        let mut mask = None;
        for candidate in &self.candidates {
            if self.budget.exhausted() {
                break;
            }
            if !index.applies(candidate.rule) {
                continue;
            }
            let ancestors = &mut self.ancestors;
            if !ancestors.may_hold(dom, node, &mut mask, candidate.ancestors) {
                self.budget.spend(1);
                continue;
            }
            let rule = &index.rules[candidate.rule as usize];
            let selector = &rule.selectors.selectors()[candidate.selector as usize];
            let (hit, steps) = selector.matches_in_steps(dom, node);
            any |= hit;
            let hit = hit && request.states.contains(selector.part_states());
            let declarations = if hit {
                rule.declarations.declarations.len()
            } else {
                0
            };
            if self.budget.spend(steps + declarations) && hit {
                self.matched.push((*candidate, selector.specificity()));
            }
        }
        self.sort_matched();
        any
    }

    /// Reduces `matched` to the most specific selector of each rule, and
    /// brings the rules into cascade order.
    fn sort_matched(&mut self) {
        let rules = &self.index.rules;
        let matched = &mut self.matched;
        matched.sort_unstable_by_key(|&(candidate, specificity)| {
            (candidate.rule, Reverse(specificity), candidate.selector)
        });
        matched.dedup_by_key(|(candidate, _)| candidate.rule);
        matched.sort_unstable_by_key(|&(candidate, specificity)| {
            let rule = candidate.rule;
            (rules[rule as usize].origin, specificity, rule)
        });
    }

    /// Fills `blocks` with the declaration blocks that apply to `request`, in
    /// cascade order. The rules must be in `matched` already.
    pub(super) fn collect_blocks(&mut self, request: &StyleRequest<'_>) {
        self.blocks.clear();
        self.starting_matched = false;
        let index = self.index;
        let starting = index.starting_style().filter(|_| request.starting);
        if let Some(starting) = starting {
            let found = self.match_starting_rules(starting, request);
            if !found.is_empty() {
                self.starting_matched = true;
                self.merge_starting_rules(starting, &found);
            }
        }
        if !self.starting_matched {
            let rules = self.matched.iter();
            let rules = rules.map(|&(candidate, _)| &index.rules[candidate.rule as usize]);
            self.blocks.extend(rules.map(Block::of_rule));
        }
        // The `style` attribute comes after every author rule.
        if request.pseudo.is_none()
            && let Some(declarations) = (self.attribute)(request.node)
        {
            self.blocks.push(Block {
                declarations,
                source: StyleOrigin::StyleAttribute(request.node),
                origin: Origin::Author,
            });
        }
    }

    /// The rules of `starting`, the index of the `@starting-style` rules, that
    /// match `request`.
    fn match_starting_rules(
        &mut self,
        starting: &RuleIndex,
        request: &StyleRequest<'_>,
    ) -> Vec<StartingMatch> {
        let (dom, node) = (self.dom, request.node);
        self.candidates.clear();
        starting.candidates(dom, node, request.pseudo, &mut self.candidates);
        let mut found = Vec::new();
        let mut mask = None;
        for candidate in &self.candidates {
            if !starting.applies(candidate.rule) {
                continue;
            }
            let ancestors = &mut self.ancestors;
            if !ancestors.may_hold(dom, node, &mut mask, candidate.ancestors) {
                self.budget.spend(1);
                continue;
            }
            let rule = &starting.rules[candidate.rule as usize];
            let selector = &rule.selectors.selectors()[candidate.selector as usize];
            let (hit, steps) = selector.matches_in_steps(dom, node);
            let steps = steps + rule.declarations.declarations.len();
            if self.budget.spend(steps) && hit {
                found.push((candidate.rule, selector.specificity()));
            }
        }
        found.sort_unstable_by_key(|&(rule, specificity)| (rule, Reverse(specificity)));
        found.dedup_by_key(|(rule, _)| *rule);
        found
    }

    /// Fills `blocks` with the rules of `matched` and those of `starting` that
    /// are in `found`, in the cascade order of both together.
    fn merge_starting_rules(&mut self, starting: &'a RuleIndex, found: &[StartingMatch]) {
        // The place of a rule in source order. A starting-style rule comes
        // before the first other rule that follows it in the sheets, and
        // after the starting-style rules before it.
        let place = |rule: u32| (rule, 1, 0);
        let starting_place = |rule: u32| (starting.after[rule as usize], 0, rule);

        let index = self.index;
        let matched = self.matched.iter().map(|&(candidate, specificity)| {
            let rule = &index.rules[candidate.rule as usize];
            (rule, specificity, place(candidate.rule))
        });
        let found = found.iter().map(|&(number, specificity)| {
            let rule = &starting.rules[number as usize];
            (rule, specificity, starting_place(number))
        });
        let mut merged: Vec<(&'a IndexedRule, Specificity, (u32, u32, u32))> =
            matched.chain(found).collect();
        merged
            .sort_unstable_by_key(|&(rule, specificity, place)| (rule.origin, specificity, place));
        let rules = merged.into_iter().map(|(rule, ..)| rule);
        self.blocks.extend(rules.map(Block::of_rule));
    }
}
