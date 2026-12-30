//! What names stand for in the expressions of a document.
//!
//! The names of a loop hide those of the loops around it, and all of them
//! hide the sources. [`resolve`] is the only place with that rule.

use std::borrow::Cow;

use super::{Sources, definition::LoopDef};
use crate::{
    Dom, NodeId,
    bind::{Number, Scope, Value},
};

/// What a name stands for. The numbers are indices into the loops around the
/// expression.
pub(super) enum Name {
    /// The entry of a loop.
    Item(usize),
    /// The number of the entry of a loop.
    Index(usize),
    Source,
}

/// What `name` stands for inside of `loops`, the outermost of which is first.
pub(super) fn resolve<'l>(
    loops: impl DoubleEndedIterator<Item = &'l LoopDef> + ExactSizeIterator,
    name: &str,
) -> Name {
    for (level, names) in loops.enumerate().rev() {
        if *names.item == *name {
            return Name::Item(level);
        }
        if names.index.as_deref() == Some(name) {
            return Name::Index(level);
        }
    }
    Name::Source
}

/// The entry of a loop that is evaluated at the moment.
pub(super) struct LoopFrame<'d, 's> {
    pub(super) names: &'d LoopDef,
    pub(super) value: Value<'s>,
    pub(super) position: usize,
    /// Whether the entry changed at this update.
    pub(super) changed: bool,
}

/// The scope of bindings: the entries of the loops around them, then the
/// sources.
#[derive(Clone, Copy)]
pub(super) struct BindingScope<'f, 'd, 's> {
    pub(super) sources: &'s dyn Sources,
    /// The loops, outermost first.
    pub(super) frames: &'f [LoopFrame<'d, 's>],
}

impl<'s> BindingScope<'_, '_, 's> {
    /// What `name` is if a loop declares it.
    fn loop_value(&self, name: &str) -> Option<Value<'s>> {
        match resolve(self.frames.iter().map(|frame| frame.names), name) {
            Name::Item(level) => Some(self.frames[level].value.clone()),
            Name::Index(level) => {
                let position = self.frames[level].position as u128;
                Some(Value::Number(Number::from_u128(position)))
            }
            Name::Source => None,
        }
    }

    /// The source `name`. One without a value is null.
    fn source_value(&self, name: &str) -> Value<'s> {
        self.sources
            .value(name)
            .map_or(Value::Null, Value::from_reflect)
    }
}

impl<'s> Scope<'s> for BindingScope<'_, '_, 's> {
    fn get(&self, name: &str) -> Option<Value<'s>> {
        let value = self.loop_value(name);
        Some(value.unwrap_or_else(|| self.source_value(name)))
    }
}

/// The scope of the arguments of an action. In addition to a
/// [`BindingScope`], `value` and `checked` read the target of the event. They
/// hide sources of these names, but not the names of loops.
pub(super) struct ActionScope<'f, 'd, 's> {
    scope: BindingScope<'f, 'd, 's>,
    value: Value<'static>,
    checked: Value<'static>,
}

impl<'f, 'd, 's> ActionScope<'f, 'd, 's> {
    pub(super) fn new(scope: BindingScope<'f, 'd, 's>, dom: &Dom, target: NodeId) -> Self {
        let value = dom
            .value(target)
            .map_or(Value::Null, |value| Value::String(Cow::Owned(value)));
        let checked = if dom.tag(target) == Some("input") {
            Value::Bool(dom.checked(target))
        } else {
            Value::Null
        };
        ActionScope {
            scope,
            value,
            checked,
        }
    }
}

impl<'s> Scope<'s> for ActionScope<'_, '_, 's> {
    fn get(&self, name: &str) -> Option<Value<'s>> {
        let value = self.scope.loop_value(name);
        Some(value.unwrap_or_else(|| match name {
            "value" => self.value.clone(),
            "checked" => self.checked.clone(),
            _ => self.scope.source_value(name),
        }))
    }
}
