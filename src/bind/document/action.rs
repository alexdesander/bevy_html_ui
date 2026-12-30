//! Runs the markup actions of an element.

use std::collections::HashMap;

use super::{
    Bindings, Sources,
    definition::ActionDef,
    scope::{ActionScope, BindingScope},
    state::BlockState,
    update::report_once,
};
use crate::{
    Dom, Location, NodeId,
    bind::{EvalError, EvalErrorKind, Expression, Formatters, OwnedValue, Scope},
    diagnostic::Diagnostics,
};

/// An event that was dispatched, for the actions on its way.
#[derive(Clone, Copy)]
pub(crate) struct ActionEvent<'a> {
    /// Its name, such as `click`.
    pub(crate) name: &'a str,
    pub(crate) target: NodeId,
}

/// Where the arguments that fail are reported.
pub(crate) struct ArgumentReports<'a> {
    pub(crate) diagnostics: &'a mut Diagnostics,
    /// The kinds of errors that were reported since each argument last
    /// succeeded, by where the argument is. They are not reported again.
    pub(crate) failing: &'a mut HashMap<Location, Vec<EvalErrorKind>>,
}

impl ActionDef {
    /// Whether it is an action of `element` for `event`.
    fn is_for(&self, element: NodeId, event: &str, state: &BlockState) -> bool {
        self.event == event && state.nodes.get(self.node) == Some(&element)
    }
}

impl Bindings {
    /// Whether some element declares an action for the event `event`.
    pub(crate) fn has_actions(&self, event: &str) -> bool {
        self.events.contains(event)
    }

    /// The name and the arguments of each action that `element` declares for
    /// `event`.
    ///
    /// The arguments are evaluated as the sources are at the moment, in the
    /// loops around the element. One that fails is null.
    pub(crate) fn fire(
        &self,
        dom: &Dom,
        element: NodeId,
        event: ActionEvent,
        sources: &dyn Sources,
        formatters: &Formatters,
        reports: &mut ArgumentReports,
    ) -> Vec<(String, Vec<OwnedValue>)> {
        let Some(located) = self.locate(dom, element, sources, formatters, |block, state| {
            let mut actions = block.actions.iter();
            actions.any(|action| action.is_for(element, event.name, state))
        }) else {
            return Vec::new();
        };
        let scope = BindingScope {
            sources,
            frames: &located.frames,
        };
        let scope = ActionScope::new(scope, dom, event.target);
        let mut fired = Vec::new();
        for action in &located.block.actions {
            if !action.is_for(element, event.name, located.state) {
                continue;
            }
            let mut arguments = Vec::with_capacity(action.arguments.len());
            for (index, argument) in action.arguments.iter().enumerate() {
                // One that does not parse was reported at the compile.
                let Some(expression) = &argument.expression else {
                    arguments.push(OwnedValue::Null);
                    continue;
                };
                let at = argument.location;
                match self.argument(expression, &scope, formatters) {
                    Ok(value) => {
                        reports.failing.remove(&at);
                        arguments.push(value);
                    }
                    Err(error) => {
                        let message = format!(
                            "argument {} of the action `{}` failed: {}",
                            index + 1,
                            action.name,
                            error.message
                        );
                        let error = EvalError::new(error.kind, message);
                        let known = reports.failing.entry(at).or_default();
                        report_once(reports.diagnostics, known, at, &error);
                        arguments.push(OwnedValue::Null);
                    }
                }
            }
            fired.push((action.name.clone(), arguments));
        }
        fired
    }

    fn argument<'s>(
        &self,
        expression: &Expression,
        scope: &dyn Scope<'s>,
        formatters: &Formatters,
    ) -> Result<OwnedValue, EvalError> {
        let value = expression.evaluate(scope, formatters, self.translator.as_deref())?;
        OwnedValue::of(&value)
            .ok_or_else(|| EvalError::wrong_type(format!("{} cannot be copied", value.describe())))
    }
}
