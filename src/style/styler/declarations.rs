//! Applying winning declarations to a style, with `var()` substituted.

use std::{collections::HashMap, sync::Arc};

use super::{
    Budget,
    cascade::{Longhands, Winner},
};
use crate::{
    ImageBase, Location,
    css::{
        CssWide, DeclarationBlock, Declared, PropertyId, PropertyValue, Shorthand, css_wide,
        parse_shorthand, parse_value,
    },
    style::{
        ComputedStyle, CustomProperties, Report, StyleOrigin,
        computed::Units,
        index::RuleIndex,
        variables::{Invalid, substitute},
    },
};

/// Sets the longhands of one style from declarations.
pub(super) struct DeclarationApplier<'a> {
    pub(super) style: &'a mut ComputedStyle,
    pub(super) parent: &'a ComputedStyle,
    pub(super) units: Units,
    pub(super) budget: &'a mut Budget,
    pub(super) report: &'a mut Report<'a>,
    pub(super) substitutions: &'a mut Substitutions,
    pub(super) index: &'a RuleIndex,
}

impl DeclarationApplier<'_> {
    /// Applies the winning declarations of an element. For the root element,
    /// `rem` follows its own font size once that is set.
    pub(super) fn apply_all(&mut self, longhands: &Longhands<'_>, is_root: bool) {
        // `font-size` comes first because `em` follows it, then `color`
        // because `currentcolor` follows it.
        if let Some(winner) = longhands.get(&PropertyId::FontSize) {
            self.apply(&PropertyId::FontSize, winner);
        }
        if is_root {
            self.units.rem = self.style.font_size;
        }
        if let Some(winner) = longhands.get(&PropertyId::Color) {
            self.apply(&PropertyId::Color, winner);
        }
        self.style.initial_borders();
        for (property, winner) in longhands.iter() {
            if !matches!(property, PropertyId::FontSize | PropertyId::Color) {
                self.apply(property, winner);
            }
        }
    }

    /// Applies the longhands of the keyframe `block`, which is in `source`,
    /// in the same order.
    pub(super) fn apply_keyframe(&mut self, block: &DeclarationBlock, source: StyleOrigin) {
        let pass_of = |property: &PropertyId| match property {
            PropertyId::FontSize => 0,
            PropertyId::Color => 1,
            _ => 2,
        };
        for pass in 0..3 {
            for declaration in &block.declarations {
                let property = &declaration.property;
                if pass_of(property) == pass && property.index().is_some() {
                    let value = &declaration.value;
                    self.apply(property, Winner { value, source });
                }
            }
        }
    }

    /// Sets `property` from its winning declaration.
    fn apply(&mut self, property: &PropertyId, winner: Winner<'_>) {
        match winner.value {
            Declared::Value(value) => self.apply_value(property, value),
            Declared::Keyword(keyword) => self.apply_keyword(property, *keyword),
            Declared::WithVariables {
                text,
                shorthand,
                location,
            } => self.apply_with_variables(
                property,
                &VariableText {
                    text,
                    shorthand: *shorthand,
                    source: winner.source,
                    location: *location,
                    base: self.index.base(winner.source),
                },
            ),
            Declared::Custom { .. } => {}
        }
    }

    /// Sets `property` from a declaration that holds `var()`.
    fn apply_with_variables(&mut self, property: &PropertyId, declaration: &VariableText<'_>) {
        let substitutions = &mut *self.substitutions;
        if !Arc::ptr_eq(&substitutions.custom, &self.style.custom) {
            substitutions.custom = self.style.custom.clone();
            substitutions.done.clear();
        }
        let custom = &substitutions.custom;
        let key = (
            declaration.text.as_ptr(),
            declaration.shorthand.ok_or(property.index()),
        );
        let substituted = substitutions
            .done
            .entry(key)
            .or_insert_with(|| declaration.substitute(property, custom, self.budget, self.report));
        let keyword = match substituted {
            Substituted::Keyword(keyword) => *keyword,
            Substituted::Values(values) => {
                match values.iter().find(|(longhand, _)| longhand == property) {
                    Some((_, value)) => {
                        // `apply_value` would borrow all of `self`, which
                        // `value` is a part of.
                        let (style, budget) = (&mut *self.style, &mut *self.budget);
                        return apply_value(
                            style,
                            budget,
                            property,
                            value,
                            self.parent,
                            &self.units,
                        );
                    }
                    None => CssWide::Unset,
                }
            }
        };
        self.apply_keyword(property, keyword);
    }

    fn apply_value(&mut self, property: &PropertyId, value: &PropertyValue) {
        let (style, budget) = (&mut *self.style, &mut *self.budget);
        apply_value(style, budget, property, value, self.parent, &self.units);
    }

    fn apply_keyword(&mut self, property: &PropertyId, keyword: CssWide) {
        let inherits = match keyword {
            // As in Chromium, which does not let `content` inherit.
            CssWide::Inherit => *property != PropertyId::Content,
            CssWide::Initial => false,
            CssWide::Unset => property.inherited(),
        };
        if inherits {
            self.style.inherit_property(self.parent, property);
        } else if let Some(initial) = property.initial() {
            self.style
                .apply(property, &initial, self.parent, &self.units);
        }
    }
}

/// Sets `property` of `style` to the computed form of `value`, unless that
/// takes more steps than `budget` has left.
fn apply_value(
    style: &mut ComputedStyle,
    budget: &mut Budget,
    property: &PropertyId,
    value: &PropertyValue,
    parent: &ComputedStyle,
    units: &Units,
) {
    let steps = value.steps();
    if steps == 0 || budget.spend(steps) {
        style.apply(property, value, parent, units);
    }
}

/// The declarations already substituted under one set of custom properties.
///
/// Most elements share the set of their parent, so they share this work, and
/// so do the longhands of one shorthand. The memo lives as long as the pass
/// and holds at most one entry per declaration.
#[derive(Default)]
pub(super) struct Substitutions {
    /// The custom properties that the entries of `done` hold for.
    custom: Arc<CustomProperties>,
    done: HashMap<SubstitutionKey, Substituted>,
}

/// Identifies a declaration by the address of its text and by what the text
/// is parsed as: its shorthand, or else the index of its longhand.
///
/// The address is enough because the sheets and `style` attributes stay in
/// place for the whole pass.
type SubstitutionKey = (*const u8, Result<Shorthand, Option<usize>>);

/// What the text of a declaration with `var()` became.
enum Substituted {
    /// A CSS-wide keyword. It is `unset` if the text is invalid at
    /// computed-value time.
    Keyword(CssWide),
    /// The value of the longhand, or of each longhand of the shorthand.
    Values(Vec<(PropertyId, PropertyValue)>),
}

/// The text of a declaration that holds `var()`.
struct VariableText<'a> {
    text: &'a str,
    /// The shorthand that the declaration sets, if it is one.
    shorthand: Option<Shorthand>,
    source: StyleOrigin,
    location: Location,
    /// What its URLs are relative to.
    base: &'a ImageBase,
}

impl VariableText<'_> {
    /// Replaces the `var()`s with the values in `custom` and parses the
    /// result as the shorthand, or else as `property`.
    fn substitute(
        &self,
        property: &PropertyId,
        custom: &CustomProperties,
        budget: &mut Budget,
        report: &mut Report<'_>,
    ) -> Substituted {
        let name = match &self.shorthand {
            Some(shorthand) => shorthand.name(),
            None => property.name(),
        };
        let substituted = if budget.exhausted() {
            Err(Invalid::Budget)
        } else {
            let (substituted, produced) = substitute(self.text, &mut |name| custom.value(name));
            budget.spend(self.text.len() + produced);
            substituted
        };
        let text = match substituted {
            Ok(text) => text,
            Err(invalid) => {
                if let Some(message) = invalid.message(name) {
                    report(self.source, self.location, message);
                }
                return Substituted::Keyword(CssWide::Unset);
            }
        };
        if let Ok(Some(keyword)) = css_wide(&text) {
            return Substituted::Keyword(keyword);
        }
        let values = match self.shorthand {
            Some(shorthand) => parse_shorthand(shorthand, &text),
            None => parse_value(property, &text).map(|value| vec![(property.clone(), value)]),
        };
        let Ok(mut values) = values else {
            let message = format!("`{name}` is invalid after `var()` substitution, so it is unset");
            report(self.source, self.location, message);
            return Substituted::Keyword(CssWide::Unset);
        };
        for (_, value) in &mut values {
            value.name_files(Some(self.base), Some(self.location));
        }
        Substituted::Values(values)
    }
}
