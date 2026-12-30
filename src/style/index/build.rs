//! Building the index from the sheets.

use super::{Candidate, Condition, IndexedKeyframes, IndexedRule, RuleIndex};
use crate::{
    css::{
        Declared, KeyframesRule, MediaQueryList, Rule, SelectorList, SheetEntry, StyleRule,
        Stylesheet, user_agent_sheet,
    },
    limits::MAX_KEYFRAMES_RULES,
    style::{Origin, StyleOrigin},
};

impl RuleIndex {
    /// The index of the default stylesheet followed by `sheets`, with every
    /// condition active.
    pub(crate) fn new(sheets: &[SheetEntry]) -> RuleIndex {
        RuleIndex::with_user_agent(user_agent_sheet(), sheets)
    }

    /// [`new`](Self::new) with `user_agent` as the default stylesheet.
    pub(crate) fn with_user_agent(user_agent: &Stylesheet, sheets: &[SheetEntry]) -> RuleIndex {
        let mut index = RuleIndex::default();
        index.add(&user_agent.rules, StyleOrigin::UserAgent, None);
        for (number, entry) in sheets.iter().enumerate() {
            let mut condition = None;
            for query in &entry.conditions {
                condition = Some(index.add_condition(condition, query));
            }
            index.bases.push(entry.base.clone());
            index.add(&entry.sheet.rules, StyleOrigin::Sheet(number), condition);
        }
        index.active = vec![true; index.conditions.len()];
        if let Some(starting) = &mut index.starting_style {
            starting.active = vec![true; starting.conditions.len()];
        }
        index
    }

    /// Adds the condition `query` inside of `parent`, and returns its index.
    fn add_condition(&mut self, parent: Option<u32>, query: &MediaQueryList) -> u32 {
        self.conditions.push(Condition {
            parent,
            query: query.clone(),
        });
        // It fits: `MAX_RULES` bounds the rules of a sheet, and
        // `MAX_STYLESHEETS` the sheets.
        (self.conditions.len() - 1) as u32
    }

    /// Adds `rules`, which are in `sheet` and apply under `condition`.
    fn add(&mut self, rules: &[Rule], sheet: StyleOrigin, condition: Option<u32>) {
        for rule in rules {
            match rule {
                Rule::Style(style) => self.add_style_rule(style, sheet, condition),
                Rule::Media(media) => {
                    let inner = self.add_condition(condition, &media.query);
                    self.add(&media.rules, sheet, Some(inner));
                }
                Rule::StartingStyle(rules) if self.within_starting_style => {
                    self.add(rules, sheet, condition);
                }
                Rule::StartingStyle(rules) => {
                    self.add_starting_style(rules, sheet, condition);
                    self.add_starting_keyframes(rules, sheet, condition);
                }
                // The main index has the `@keyframes` of the block.
                Rule::Keyframes(_) if self.within_starting_style => {}
                Rule::Keyframes(keyframes) => self.add_keyframes(keyframes, sheet, condition),
                Rule::Import(_) | Rule::FontFace(_) => {}
            }
        }
    }

    fn add_style_rule(&mut self, style: &StyleRule, sheet: StyleOrigin, condition: Option<u32>) {
        self.file_selectors(&style.selectors, self.rules.len() as u32);
        let mut declarations = style.declarations.clone();
        for declaration in &mut declarations.declarations {
            if let Declared::Value(value) = &mut declaration.value {
                value.name_files(Some(self.base(sheet)), None);
            }
        }
        self.rules.push(IndexedRule {
            source: style.source.clone(),
            location: style.location,
            origin: match sheet {
                StyleOrigin::UserAgent => Origin::UserAgent,
                _ => Origin::Author,
            },
            sheet,
            selectors: style.selectors.clone(),
            declarations,
            condition,
        });
    }

    /// Files the selectors of the rule `rule`, and notes what they depend on.
    fn file_selectors(&mut self, selectors: &SelectorList, rule: u32) {
        for (number, selector) in selectors.selectors().iter().enumerate() {
            let file = match selector.pseudo_element() {
                None => &mut self.elements,
                Some(pseudo) => {
                    // A control part is always styled with its control, so it
                    // does not count.
                    self.has_pseudo |= !pseudo.is_control_part();
                    &mut self.pseudo[pseudo as usize]
                }
            };
            file.add(
                selector.bucket(),
                Candidate {
                    rule,
                    selector: number as u32,
                    ancestors: selector.ancestor_mask(),
                },
            );
            self.features |= selector.features();
            self.states.merge(selector.state_positions());
            selector.dependencies(&mut |name| {
                self.attributes.insert(name.into());
            });
        }
    }

    /// Adds the style rules of a `@starting-style` block to the index that
    /// holds them.
    fn add_starting_style(&mut self, rules: &[Rule], sheet: StyleOrigin, condition: Option<u32>) {
        // The conditions around the block, from the inside out.
        let mut queries = Vec::new();
        let mut next = condition;
        while let Some(index) = next {
            let condition = &self.conditions[index as usize];
            queries.push(&condition.query);
            next = condition.parent;
        }
        let starting = self.starting_style.get_or_insert_with(|| {
            Box::new(RuleIndex {
                within_starting_style: true,
                ..RuleIndex::default()
            })
        });
        // Adding a rule resolves its URLs against its sheet.
        if starting.bases.len() != self.bases.len() {
            starting.bases.clone_from(&self.bases);
        }
        let mut condition = None;
        for query in queries.into_iter().rev() {
            condition = Some(starting.add_condition(condition, query));
        }
        starting.add(rules, sheet, condition);
        let before = self.rules.len() as u32;
        starting.after.resize(starting.rules.len(), before);
    }

    /// Adds the `@keyframes` rules of a `@starting-style` block, which apply
    /// as they do anywhere else, and those of the `@media` rules in it.
    fn add_starting_keyframes(
        &mut self,
        rules: &[Rule],
        sheet: StyleOrigin,
        condition: Option<u32>,
    ) {
        for rule in rules {
            match rule {
                Rule::Media(media) => {
                    let inner = self.add_condition(condition, &media.query);
                    self.add_starting_keyframes(&media.rules, sheet, Some(inner));
                }
                Rule::StartingStyle(rules) => self.add_starting_keyframes(rules, sheet, condition),
                Rule::Keyframes(keyframes) => self.add_keyframes(keyframes, sheet, condition),
                Rule::Style(_) | Rule::Import(_) | Rule::FontFace(_) => {}
            }
        }
    }

    /// Adds a `@keyframes` rule, unless there are [`MAX_KEYFRAMES_RULES`]
    /// already.
    fn add_keyframes(&mut self, rule: &KeyframesRule, sheet: StyleOrigin, condition: Option<u32>) {
        if self.keyframes.len() >= MAX_KEYFRAMES_RULES {
            self.keyframes_left_out
                .get_or_insert((sheet, rule.location));
            return;
        }
        let position = self.keyframes.len() as u32;
        self.keyframes_by_name
            .entry(rule.name.clone())
            .or_default()
            .push(position);
        self.keyframes.push(IndexedKeyframes {
            rule: rule.clone(),
            sheet,
            condition,
        });
    }
}
