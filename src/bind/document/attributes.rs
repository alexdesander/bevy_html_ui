//! Composes the `class` and `style` attributes, which several bindings of an
//! element share.

use super::{
    definition::{Role, TargetDef},
    state::{Shown, TargetState},
};
use crate::dom::declaration_segments;

/// The bindings of a target that have a role of some kind, with what they
/// show.
fn bindings_with<'t>(
    target: &'t TargetDef,
    state: &'t TargetState,
    is_kind: impl Fn(&Role) -> bool + 't,
) -> impl Iterator<Item = (&'t Role, Option<&'t str>)> + 't {
    target
        .bindings
        .iter()
        .zip(&state.bindings)
        .filter(move |(binding, _)| is_kind(&binding.role))
        .map(|(binding, state)| {
            (
                &binding.role,
                state.shown.as_ref().and_then(Shown::as_deref),
            )
        })
}

/// The attribute without what single classes or declarations add: what the
/// binding with the role `base` gives, or else the attribute as `parsed`.
fn base<'t>(
    target: &'t TargetDef,
    state: &'t TargetState,
    base: &'t Role,
    parsed: &'t Option<String>,
) -> Option<&'t str> {
    match bindings_with(target, state, move |role| role == base).next() {
        Some((_, shown)) => shown,
        None => parsed.as_deref(),
    }
}

/// The `class` attribute: the base, with every `data-class-*` that is on
/// added and every one that is off removed.
///
/// Without any `data-class-*` it is the base exactly as written.
pub(super) fn class_attribute(target: &TargetDef, state: &TargetState) -> Option<String> {
    let base = base(target, state, &Role::ClassBase, &target.class);
    let mut toggles =
        bindings_with(target, state, |role| matches!(role, Role::Class(_))).peekable();
    if toggles.peek().is_none() {
        return base.map(str::to_owned);
    }
    let mut classes: Vec<&str> = base.unwrap_or("").split_ascii_whitespace().collect();
    let mut any_on = false;
    for (role, shown) in toggles {
        let Role::Class(name) = role else { continue };
        classes.retain(|class| class != name);
        if shown.is_some() {
            classes.push(name);
            any_on = true;
        }
    }
    (base.is_some() || any_on).then(|| classes.join(" "))
}

/// The `style` attribute: the base, then every `data-style-*` that has a
/// value, then `display: none` while `data-show` is falsy.
///
/// Without any of these declarations it is the base exactly as written.
pub(super) fn style_attribute(target: &TargetDef, state: &TargetState) -> Option<String> {
    let base = base(target, state, &Role::StyleBase, &target.style);
    let mut declarations = Vec::new();
    for (role, shown) in bindings_with(target, state, |role| matches!(role, Role::Style(_))) {
        if let (Role::Style(property), Some(value)) = (role, shown) {
            declarations.push(format!("{property}: {value}"));
        }
    }
    if bindings_with(target, state, |role| *role == Role::Show).any(|(_, shown)| shown.is_none()) {
        declarations.push("display: none".to_owned());
    }
    if declarations.is_empty() {
        return base.map(str::to_owned);
    }
    let mut text = String::new();
    if let Some(base) = base {
        let base = declaration_segments(base);
        let kept: Vec<&str> = base
            .segments
            .into_iter()
            .map(str::trim)
            .filter(|declaration| !declaration.is_empty())
            .collect();
        if !kept.is_empty() {
            text.push_str(&kept.join("; "));
            text.push_str(&base.closer);
            text.push_str("; ");
        }
    }
    text.push_str(&declarations.join("; "));
    Some(text)
}
