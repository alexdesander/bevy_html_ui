//! Custom properties and `var()`.
//!
//! - This file computes the custom properties of an element.
//! - `resolver.rs` resolves those whose values refer to each other.
//! - `substitution.rs` replaces the `var()`s in one value.
//!
//! The work is bounded. A value grows to at most [`MAX_SUBSTITUTION_BYTES`].
//! Each byte that a substitution reads or produces takes a step of the
//! styling pass's budget, and so does each custom property that an element
//! copies. A property in a `var()` cycle and a value past a bound are invalid
//! at computed-value time.
//!
//! [`MAX_SUBSTITUTION_BYTES`]: crate::limits::MAX_SUBSTITUTION_BYTES

mod resolver;
mod substitution;
#[cfg(test)]
mod tests;

pub(super) use substitution::{Invalid, substitute};

use std::{collections::HashMap, sync::Arc};

use smol_str::SmolStr;

use super::{Report, StyleOrigin, styler::Budget};
use crate::css::{CssWide, Declared};
use resolver::{Pending, Resolver};
use substitution::mentions_var;

/// The computed custom properties of an element.
///
/// Each has its name, with the leading `--`, and its value as tokens without
/// surrounding whitespace. A property without a value is absent: one that was
/// never set, that is `initial`, or that is invalid at computed-value time.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct CustomProperties {
    values: HashMap<SmolStr, Arc<str>>,
}

impl CustomProperties {
    /// The value of the custom property `name` (with its leading `--`).
    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(|value| &**value)
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &SmolStr> {
        self.values.keys()
    }

    /// [`get`](Self::get), sharing the text.
    pub(super) fn value(&self, name: &str) -> Option<Arc<str>> {
        self.values.get(name).cloned()
    }
}

/// The winning declaration of a custom property on an element.
#[derive(Clone, Copy)]
pub(super) struct CustomDeclaration<'a> {
    pub(super) name: &'a str,
    pub(super) value: &'a Declared,
    /// The sheet or `style` attribute it is in.
    pub(super) source: StyleOrigin,
}

/// The value that an animation gives to a custom property.
pub(super) struct CustomOverride {
    pub(super) name: SmolStr,
    pub(super) value: Declared,
    /// The sheet of the `@keyframes`.
    pub(super) source: StyleOrigin,
}

impl CustomOverride {
    /// The override as a declaration.
    pub(super) fn declaration(&self) -> CustomDeclaration<'_> {
        CustomDeclaration {
            name: &self.name,
            value: &self.value,
            source: self.source,
        }
    }
}

/// The custom properties of an element with the winning declarations
/// `declared`, whose parent has the custom properties `parent`.
///
/// `declared` is in order of precedence, highest first. If the budget runs
/// out, the element keeps those of its parent.
pub(super) fn compute_custom(
    parent: &Arc<CustomProperties>,
    declared: &[CustomDeclaration],
    budget: &mut Budget,
    report: &mut Report<'_>,
) -> Arc<CustomProperties> {
    if declared.is_empty() {
        return parent.clone();
    }
    let declared_bytes: usize = declared
        .iter()
        .map(|declaration| match declaration.value {
            Declared::Custom { text, .. } => text.len(),
            _ => 0,
        })
        .sum();
    if !budget.spend(parent.values.len() + declared_bytes) {
        return parent.clone();
    }
    let mut values = parent.values.clone();
    let mut pending = Vec::new();
    for declaration in declared {
        match declaration.value {
            Declared::Keyword(CssWide::Initial) => {
                values.remove(declaration.name);
            }
            // Custom properties inherit, so `inherit` and `unset` both keep
            // the value of the parent.
            Declared::Keyword(_) => {}
            Declared::Custom { text, location } if mentions_var(text) => {
                pending.push(Pending::new(
                    declaration.name,
                    text.clone(),
                    declaration.source,
                    *location,
                ));
            }
            Declared::Custom { text, .. } => {
                values.insert(declaration.name.into(), text.clone());
            }
            Declared::Value(_) | Declared::WithVariables { .. } => {}
        }
    }
    if !pending.is_empty() {
        for (name, value) in Resolver::new(pending, &values, budget, report).resolve_all() {
            match value {
                Some(value) => values.insert(name.into(), value),
                None => values.remove(name),
            };
        }
    }
    Arc::new(CustomProperties { values })
}
