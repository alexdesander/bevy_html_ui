//! Matches elements against selectors.
//!
//! The compounds of a selector are matched from right to left. A compound that
//! fails tells the combinators to its right which other elements are still
//! worth trying, so that no element is tried twice in vain. A match allocates
//! nothing, and the number of its steps is limited.

use std::{cell::Cell, iter};

use super::{
    AttributeOperator, AttributeSelector, Combinator, Component, Nth, Selector, SelectorList,
    Specificity,
};
use crate::{Dom, ElementState, NodeId, NodeKind, limits::MAX_MATCH_STEPS};

impl Selector {
    /// Whether the element `node` matches. A node that is no element never
    /// matches. Neither does an element if the match takes more than
    /// [`MAX_MATCH_STEPS`] steps.
    pub fn matches(&self, dom: &Dom, node: NodeId) -> bool {
        self.pseudo_element().is_none() && self.matches_in_steps(dom, node).0
    }

    /// Whether the element `node` matches, and how many steps the match took. A
    /// pseudo-element at the end of the selector is ignored.
    pub(crate) fn matches_in_steps(&self, dom: &Dom, node: NodeId) -> (bool, usize) {
        let matching = Matching {
            dom,
            steps: Cell::new(0),
        };
        let matched =
            dom.tag(node).is_some() && matching.complex(&self.components, node) == Outcome::Matched;
        let steps = matching.steps.get();
        (matched && steps <= MAX_MATCH_STEPS, steps)
    }
}

impl SelectorList {
    /// The highest specificity among the selectors that match the element
    /// `node`, or `None` if none does.
    pub fn matches(&self, dom: &Dom, node: NodeId) -> Option<Specificity> {
        self.selectors()
            .iter()
            .filter(|selector| selector.matches(dom, node))
            .map(Selector::specificity)
            .max()
    }

    /// Whether any selector matches the element `node`.
    pub(crate) fn matches_any(&self, dom: &Dom, node: NodeId) -> bool {
        self.selectors()
            .iter()
            .any(|selector| selector.matches(dom, node))
    }
}

/// How a match of a compound and those on its left ended. If it failed, this
/// tells the combinators on its right whether trying further elements can help,
/// as in Servo's `selectors` crate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Outcome {
    Matched,
    /// Another earlier sibling may still match.
    RestartFromClosestLaterSibling,
    /// Only another ancestor may still match.
    RestartFromClosestDescendant,
    /// No other element can match.
    NotMatchedGlobally,
}

/// One match of a selector, and the steps it has taken.
struct Matching<'a> {
    dom: &'a Dom,
    steps: Cell<usize>,
}

impl Matching<'_> {
    /// Counts a step. Returns false once the match has taken more than
    /// [`MAX_MATCH_STEPS`]. From then on its result does not count, and every
    /// loop ends.
    fn step(&self) -> bool {
        let steps = self.steps.get() + 1;
        self.steps.set(steps);
        steps <= MAX_MATCH_STEPS
    }

    /// Matches `components`, which are a compound and everything on its left.
    /// The compound is matched with `node`.
    fn complex(&self, components: &[Component], node: NodeId) -> Outcome {
        if !self.step() {
            return Outcome::NotMatchedGlobally;
        }
        let mut components = components.iter();
        let combinator = loop {
            match components.next() {
                None => return Outcome::Matched,
                Some(Component::Combinator(combinator)) => break combinator,
                Some(component) if self.simple(component, node) => {}
                Some(_) => return Outcome::RestartFromClosestLaterSibling,
            }
        };
        let rest = components.as_slice();
        let not_found = match combinator {
            Combinator::NextSibling | Combinator::LaterSibling => {
                Outcome::RestartFromClosestDescendant
            }
            Combinator::Child | Combinator::Descendant => Outcome::NotMatchedGlobally,
        };
        let mut element = node;
        loop {
            let next = match combinator {
                Combinator::Child | Combinator::Descendant => self
                    .dom
                    .parent(element)
                    .filter(|&parent| self.dom.tag(parent).is_some()),
                Combinator::NextSibling | Combinator::LaterSibling => {
                    self.elements(element, Dom::previous_sibling).next()
                }
            };
            let Some(next) = next else {
                return not_found;
            };
            element = next;
            let outcome = self.complex(rest, element);
            match (outcome, combinator) {
                (Outcome::Matched | Outcome::NotMatchedGlobally, _)
                | (_, Combinator::NextSibling) => {
                    return outcome;
                }
                (_, Combinator::Child) => return Outcome::RestartFromClosestDescendant,
                (Outcome::RestartFromClosestDescendant, Combinator::LaterSibling) => {
                    return outcome;
                }
                _ => {}
            }
        }
    }

    /// Whether `node` matches any selector of `list`.
    fn any(&self, list: &SelectorList, node: NodeId) -> bool {
        list.selectors()
            .iter()
            .any(|selector| self.complex(&selector.components, node) == Outcome::Matched)
    }

    /// Whether `node` matches a single component.
    fn simple(&self, component: &Component, node: NodeId) -> bool {
        if !self.step() {
            return false;
        }
        let dom = self.dom;
        let before = || self.elements(node, Dom::previous_sibling);
        let after = || self.elements(node, Dom::next_sibling);
        let same_tag = |other: &NodeId| dom.tag(*other) == dom.tag(node);
        match component {
            Component::Combinator(_) => false,
            Component::Type(tag) => dom.tag(node) == Some(tag.as_str()),
            Component::Id(id) => dom.id(node) == Some(id.as_str()),
            Component::Class(class) => dom.has_class(node, class),
            Component::Attribute(attribute) => matches_attribute(attribute, dom, node),
            Component::Root => dom.document_element() == Some(node),
            Component::Empty => {
                dom.children(node)
                    .take_while(|_| self.step())
                    .all(|child| match dom.kind(child) {
                        Some(NodeKind::Text(text)) => text.is_empty(),
                        _ => false,
                    })
            }
            Component::FirstChild => before().next().is_none(),
            Component::LastChild => after().next().is_none(),
            Component::OnlyChild => before().next().is_none() && after().next().is_none(),
            Component::FirstOfType => before().find(same_tag).is_none(),
            Component::LastOfType => after().find(same_tag).is_none(),
            Component::OnlyOfType => {
                before().find(same_tag).is_none() && after().find(same_tag).is_none()
            }
            Component::NthChild(nth) => nth.matches(before().count()),
            Component::NthLastChild(nth) => nth.matches(after().count()),
            Component::NthOfType(nth) => nth.matches(before().filter(same_tag).count()),
            Component::NthLastOfType(nth) => nth.matches(after().filter(same_tag).count()),
            Component::State(state) => dom.state(node).contains(*state),
            Component::FocusWithin => dom.state(node).contains(ElementState::FOCUS_WITHIN),
            Component::Enabled => {
                dom.control_kind(node)
                    .is_some_and(|kind| kind.can_be_disabled())
                    && !dom.state(node).contains(ElementState::DISABLED)
            }
            Component::ReadOnly => !dom.state(node).contains(ElementState::READ_WRITE),
            Component::Not(list) => !self.any(list, node),
            Component::Is(list) => self.any(list, node),
        }
    }

    /// The siblings of `node` that are elements, in the direction of `next`,
    /// the nearest first. Each node on the way counts as a step.
    fn elements(
        &self,
        node: NodeId,
        next: fn(&Dom, NodeId) -> Option<NodeId>,
    ) -> impl Iterator<Item = NodeId> + '_ {
        iter::successors(next(self.dom, node), move |&node| next(self.dom, node))
            .take_while(move |_| self.step())
            .filter(move |&node| self.dom.tag(node).is_some())
    }
}

impl Nth {
    /// Whether an element with `before` others before it is at one of the
    /// positions.
    fn matches(self, before: usize) -> bool {
        let (a, b) = (i64::from(self.a), i64::from(self.b));
        let position = before as i64 + 1;
        if a == 0 {
            return position == b;
        }
        let steps = position - b;
        steps % a == 0 && steps / a >= 0
    }
}

fn matches_attribute(attribute: &AttributeSelector, dom: &Dom, node: NodeId) -> bool {
    let Some(value) = dom.attribute(node, &attribute.name) else {
        return false;
    };
    let Some((operator, expected)) = &attribute.test else {
        return true;
    };
    let (value, expected) = (value.as_bytes(), expected.as_bytes());
    let equal = |a: &[u8], b: &[u8]| {
        if attribute.case_insensitive {
            a.eq_ignore_ascii_case(b)
        } else {
            a == b
        }
    };
    match operator {
        AttributeOperator::Equal => equal(value, expected),
        AttributeOperator::Includes => {
            !expected.is_empty()
                && !expected.iter().any(u8::is_ascii_whitespace)
                && value
                    .split(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0C'))
                    .any(|word| equal(word, expected))
        }
        AttributeOperator::DashMatch => {
            equal(value, expected)
                || value.len() > expected.len()
                    && value[expected.len()] == b'-'
                    && equal(&value[..expected.len()], expected)
        }
        AttributeOperator::Prefix => {
            !expected.is_empty()
                && value.len() >= expected.len()
                && equal(&value[..expected.len()], expected)
        }
        AttributeOperator::Suffix => {
            !expected.is_empty()
                && value.len() >= expected.len()
                && equal(&value[value.len() - expected.len()..], expected)
        }
        AttributeOperator::Substring => {
            !expected.is_empty()
                && value
                    .windows(expected.len())
                    .any(|window| equal(window, expected))
        }
    }
}
