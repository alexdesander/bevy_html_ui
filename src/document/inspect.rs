//! Which rules match an element, for the inspector.

use super::{Document, style_attributes::StyleAttribute};
use crate::{
    Location, NodeId, Specificity,
    css::{DeclarationBlock, PseudoElement},
    limits::MAX_MATCHED_RULES,
    style::{StyleOrigin, Styler},
};

/// A style rule that matches an element, or the element's `style` attribute.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MatchedRule {
    /// The most specific of the selectors that match, as written. It is
    /// `element.style` for the `style` attribute.
    pub selector: String,
    /// The specificity of the selector. `None` for the `style` attribute.
    pub specificity: Option<Specificity>,
    /// The sheet or attribute that has the rule.
    pub origin: StyleOrigin,
    /// Where the rule starts, if it is in an author sheet.
    pub location: Option<Location>,
    /// The valid declarations in source order. Shorthands are not expanded.
    pub declarations: Vec<MatchedDeclaration>,
}

/// The first rules that match an element, and how many match in total.
#[derive(Default)]
pub(crate) struct MatchedRules {
    /// The rules, up to [`MAX_MATCHED_RULES`].
    pub(crate) rules: Vec<MatchedRule>,
    /// How many match, together with those that the limit leaves out.
    pub(crate) total: usize,
}

/// A declaration of a rule that matches.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MatchedDeclaration {
    /// The declaration as written, without the semicolon and `!important`.
    pub text: String,
    /// Whether the declaration is marked `!important`.
    pub important: bool,
}

impl MatchedDeclaration {
    /// The declarations of `block`, which was parsed from `source`.
    fn from_block(block: &DeclarationBlock, source: &str) -> Vec<Self> {
        block
            .declarations
            // The longhands of a shorthand have the same span.
            .chunk_by(|a, b| a.span == b.span)
            .filter_map(|longhands| {
                let declaration = longhands.first()?;
                let span = &declaration.span;
                let text = source.get(span.start as usize..span.end as usize)?;
                Some(Self {
                    text: text.trim_end().to_owned(),
                    important: declaration.important,
                })
            })
            .collect()
    }
}

impl MatchedRule {
    fn of_attribute(node: NodeId, attribute: &StyleAttribute) -> MatchedRule {
        MatchedRule {
            selector: "element.style".into(),
            specificity: None,
            origin: StyleOrigin::StyleAttribute(node),
            location: None,
            declarations: MatchedDeclaration::from_block(&attribute.block, &attribute.text),
        }
    }
}

impl Document {
    /// The rules that match an element or pseudo-element, the winning ones
    /// first, up to [`MAX_MATCHED_RULES`].
    ///
    /// The `style` attribute comes first. The rules follow by descending
    /// origin, specificity and source order. They are the rules of the sheets
    /// that the last styling pass used, matched on the tree as it is.
    pub fn matched_rules(&self, node: NodeId, pseudo: Option<PseudoElement>) -> Vec<MatchedRule> {
        self.count_matched_rules(node, pseudo).rules
    }

    /// The [`matched_rules`](Self::matched_rules), and how many there would be
    /// without a limit.
    pub(crate) fn count_matched_rules(
        &self,
        node: NodeId,
        pseudo: Option<PseudoElement>,
    ) -> MatchedRules {
        if self.dom.tag(node).is_none() || self.style(node).is_none() {
            return MatchedRules::default();
        }
        let declarations = |node| self.attributes.declarations(node);
        let mut styler = Styler::new(
            &self.dom,
            &self.index,
            &declarations,
            &self.viewport,
            &self.source_locations,
            &self.styles,
        );
        styler.parts = Some(&self.scrollbar_parts);
        styler.sliders = Some(&self.slider_parts);

        let mut rules = Vec::new();
        if pseudo.is_none()
            && let Some(attribute) = self.attributes.get(node)
        {
            rules.push(MatchedRule::of_attribute(node, attribute));
        }
        let matches = styler.matches(node, pseudo);
        let total = rules.len() + matches.len();
        for &(candidate, specificity) in matches.iter().rev().take(MAX_MATCHED_RULES - rules.len())
        {
            let rule = &self.index.rules[candidate.rule as usize];
            let span = &rule.selectors.selectors()[candidate.selector as usize].span;
            let selector = rule
                .source
                .get(span.start as usize..span.end as usize)
                .unwrap_or_default();
            rules.push(MatchedRule {
                selector: selector.trim_end().to_owned(),
                specificity: Some(specificity),
                origin: rule.sheet,
                location: matches!(rule.sheet, StyleOrigin::Sheet(_)).then_some(rule.location),
                declarations: MatchedDeclaration::from_block(&rule.declarations, &rule.source),
            });
        }
        MatchedRules { rules, total }
    }
}
