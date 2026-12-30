//! Finds what a two-way bound control writes, and where.

use super::{
    Bindings, Sources,
    definition::{BindingDef, BlockDef, Code, Role},
    locate::Located,
    scope::{BindingScope, Name, resolve},
    state::BlockState,
};
use crate::{
    Dom, Location, NodeId,
    bind::{
        Expression, Formatters, Value, Write, WriteError, WriteErrorKind,
        expression::PathStep,
        write::{Key, Step, control},
    },
};

/// A write whose path cannot be evaluated.
pub(in crate::bind) struct WriteFailure {
    /// Where the binding is.
    pub(in crate::bind) location: Location,
    pub(in crate::bind) error: WriteError,
}

/// Where a write goes: the name of a source and the steps below it.
type Destination<'a> = (&'a str, Vec<Step>);

impl Bindings {
    /// The write of the control `node` at its `input` event. The indices in
    /// its path are read from `sources`.
    ///
    /// `None` if the control is not bound both ways or writes nothing, as an
    /// unchecked radio does.
    pub(in crate::bind) fn write_of(
        &self,
        dom: &Dom,
        node: NodeId,
        sources: &dyn Sources,
        formatters: &Formatters,
    ) -> Option<Result<Write, WriteFailure>> {
        if !self.two_way {
            return None;
        }
        let located = self.locate(dom, node, sources, formatters, |block, state| {
            two_way_binding(block, state, node).is_some()
        })?;
        let binding = two_way_binding(located.block, located.state, node)?;
        let value = control::value_of(dom, node)?;
        let location = binding.location();
        let Code::Expression(expression) = &binding.code else {
            return None;
        };
        Some(
            match destination(expression, &located, sources, formatters)? {
                Ok((source, path)) => Ok(Write::new(source, path, value, location, node)),
                Err(message) => Err(WriteFailure {
                    location,
                    error: WriteError::new(WriteErrorKind::Path, message),
                }),
            },
        )
    }
}

/// The two-way binding of the control `node`, if it is in the block.
fn two_way_binding<'a>(
    block: &'a BlockDef,
    state: &BlockState,
    node: NodeId,
) -> Option<&'a BindingDef> {
    block
        .targets
        .iter()
        .zip(&state.targets)
        .filter(|(target, target_state)| {
            !target_state.ended && state.nodes.get(target.node) == Some(&node)
        })
        .find_map(|(target, _)| {
            let mut bindings = target.bindings.iter();
            bindings.find(|binding| matches!(binding.role, Role::TwoWay(_)))
        })
}

/// Where the path `expression` leads, or the message why an index in it
/// fails.
///
/// The name of a loop's entry stands for the path of the loop's list and the
/// number of the entry. That path can start with the entry of a loop further
/// out, and so on until a source is reached.
fn destination<'a>(
    mut expression: &'a Expression,
    located: &Located<'a>,
    sources: &dyn Sources,
    formatters: &Formatters,
) -> Option<Result<Destination<'a>, String>> {
    let mut path: Vec<Step> = Vec::new();
    let mut frames = &located.frames[..];
    loop {
        // The compiler let only such paths pass, also for the lists.
        let (name, steps) = expression.writable_path()?;
        let scope = BindingScope { sources, frames };
        let steps: Result<Vec<Step>, String> = steps
            .into_iter()
            .map(|step| match step {
                PathStep::Field(name) => Ok(Step::Field(name.into())),
                PathStep::Index(index) => {
                    match expression.evaluate_step(index, &scope, formatters) {
                        Ok(value) => key(&value).map(Step::Index),
                        Err(error) => Err(error.message),
                    }
                }
            })
            .collect();
        match steps {
            Ok(steps) => path.splice(0..0, steps),
            Err(message) => return Some(Err(message)),
        };
        match resolve(frames.iter().map(|frame| frame.names), name) {
            Name::Source => return Some(Ok((name, path))),
            Name::Item(level) => {
                let position = frames[level].position as i128;
                path.insert(0, Step::Index(Key::Integer(position)));
                expression = located.lists[level];
                frames = &frames[..level];
            }
            Name::Index(_) => return None,
        }
    }
}

/// `value` as an index or a key, or the message that it is none.
fn key(value: &Value<'_>) -> Result<Key, String> {
    match value {
        Value::Number(number) => number
            .integer()
            .map(Key::Integer)
            .ok_or_else(|| format!("{number} is not an integer index")),
        Value::String(text) => Ok(Key::Text(text.as_ref().into())),
        other => Err(format!("{} is no index", other.describe())),
    }
}
