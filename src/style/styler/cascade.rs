//! The winning declaration of each property.

use std::{borrow::Cow, collections::HashSet};

use crate::{
    css::{DeclarationBlock, Declared, PropertyId},
    style::{
        Origin, StyleOrigin,
        index::IndexedRule,
        variables::{CustomDeclaration, CustomOverride},
    },
};

/// The number of longhands.
const LONGHANDS: usize = PropertyId::LONGHANDS.len();

/// The order of precedence, highest first: `!important` declarations before
/// normal ones, with the origins the other way around.
const PRECEDENCE: [(Importance, Origin); 4] = [
    (Importance::Important, Origin::UserAgent),
    (Importance::Important, Origin::Author),
    (Importance::Normal, Origin::Author),
    (Importance::Normal, Origin::UserAgent),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Importance {
    Important,
    Normal,
}

/// The declarations of one rule or of one `style` attribute.
#[derive(Clone, Copy)]
pub(super) struct Block<'a> {
    pub(super) declarations: &'a DeclarationBlock,
    /// Where the block is, for diagnostics and relative URLs.
    pub(super) source: StyleOrigin,
    pub(super) origin: Origin,
}

impl<'a> Block<'a> {
    pub(super) fn of_rule(rule: &'a IndexedRule) -> Block<'a> {
        Block {
            declarations: &rule.declarations,
            source: rule.sheet,
            origin: rule.origin,
        }
    }
}

/// The declaration that sets a longhand.
#[derive(Clone, Copy)]
pub(super) struct Winner<'a> {
    pub(super) value: &'a Declared,
    /// The sheet or `style` attribute it is in.
    pub(super) source: StyleOrigin,
}

/// The winning declaration of each longhand, by the longhand's
/// [`index`](PropertyId::index).
///
/// It is large, so it is filled in place and never moved.
pub(super) struct Longhands<'a>([Option<Winner<'a>>; LONGHANDS]);

impl<'a> Longhands<'a> {
    pub(super) fn none() -> Longhands<'a> {
        Longhands([None; LONGHANDS])
    }

    /// Takes the winning declarations of `blocks`, which are in cascade
    /// order. The custom properties go to `custom`, and the longhands that an
    /// `!important` declaration sets are listed in `important`.
    pub(super) fn choose(
        &mut self,
        blocks: &[Block<'a>],
        custom: &mut CustomWinners<'a>,
        important: &mut Vec<PropertyId>,
    ) {
        custom.clear();
        important.clear();
        // Go from the highest precedence down, so that the first declaration
        // of a property wins.
        for (importance, origin) in PRECEDENCE {
            let is_important = importance == Importance::Important;
            for block in blocks.iter().rev().filter(|block| block.origin == origin) {
                let declarations = block.declarations.declarations.iter().rev();
                for declaration in declarations.filter(|d| d.important == is_important) {
                    let winner = Winner {
                        value: &declaration.value,
                        source: block.source,
                    };
                    match &declaration.property {
                        PropertyId::Custom(name) => custom.add(name, winner, is_important),
                        property => {
                            if self.add(property, winner) && is_important {
                                important.push(property.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    /// Sets the winner of `property` unless it has one, and returns whether it
    /// had none.
    fn add(&mut self, property: &PropertyId, winner: Winner<'a>) -> bool {
        let Some(slot) = property.index().map(|index| &mut self.0[index]) else {
            return false;
        };
        let is_first = slot.is_none();
        if is_first {
            *slot = Some(winner);
        }
        is_first
    }

    /// Sets the longhands of `block` that no author declaration sets, over
    /// those of the default stylesheet.
    pub(super) fn override_user_agent(&mut self, block: &'a DeclarationBlock) {
        for declaration in &block.declarations {
            if !self.is_set_by_author(&declaration.property)
                && let Some(index) = declaration.property.index()
            {
                self.0[index] = Some(Winner {
                    value: &declaration.value,
                    source: StyleOrigin::UserAgent,
                });
            }
        }
    }

    pub(super) fn get(&self, property: &PropertyId) -> Option<Winner<'a>> {
        self.0[property.index()?]
    }

    /// Whether a declaration outside of the default stylesheet sets
    /// `property`.
    pub(super) fn is_set_by_author(&self, property: &PropertyId) -> bool {
        self.get(property)
            .is_some_and(|winner| winner.source != StyleOrigin::UserAgent)
    }

    /// The longhands that a declaration sets, in the order of
    /// [`PropertyId::LONGHANDS`].
    pub(super) fn iter(&self) -> impl Iterator<Item = (&'static PropertyId, Winner<'a>)> {
        let winners = PropertyId::LONGHANDS.iter().zip(&self.0);
        winners.filter_map(|(property, winner)| Some((property, (*winner)?)))
    }
}

/// The winning declarations of the custom properties, highest precedence
/// first.
#[derive(Default)]
pub(super) struct CustomWinners<'a> {
    declarations: Vec<CustomDeclaration<'a>>,
    /// How many of them, at the start, are `!important`.
    important: usize,
    /// The names in `declarations`.
    names: HashSet<&'a str>,
}

impl<'a> CustomWinners<'a> {
    fn clear(&mut self) {
        self.declarations.clear();
        self.important = 0;
        self.names.clear();
    }

    /// Adds the declaration `winner` of the custom property `name`, unless
    /// there is one already.
    fn add(&mut self, name: &'a str, winner: Winner<'a>, is_important: bool) {
        if self.names.insert(name) {
            self.declarations.push(CustomDeclaration {
                name,
                value: winner.value,
                source: winner.source,
            });
            self.important += usize::from(is_important);
        }
    }

    /// The declarations with those of `overrides` added, which animations
    /// make. They are above the normal declarations and below the
    /// `!important` ones.
    pub(super) fn with_overrides<'s>(
        &'s self,
        overrides: &'s [CustomOverride],
    ) -> Cow<'s, [CustomDeclaration<'s>]> {
        if overrides.is_empty() {
            return Cow::Borrowed(&self.declarations);
        }
        let (important, normal) = self.declarations.split_at(self.important);
        let names_important = |name: &str| important.iter().any(|other| other.name == name);
        let names_override = |name: &str| overrides.iter().any(|other| other.name == name);
        let mut all = important.to_vec();
        all.extend(
            overrides
                .iter()
                .filter(|animated| !names_important(&animated.name))
                .map(CustomOverride::declaration),
        );
        all.extend(normal.iter().filter(|other| !names_override(other.name)));
        Cow::Owned(all)
    }
}
