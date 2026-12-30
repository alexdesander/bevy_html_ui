//! Computes what a binding shows.

use super::{
    definition::{BindingDef, Code, ControlProperty, Role},
    state::Shown,
};
use crate::{
    bind::{EvalError, Expression, Formatters, Scope, Value, template::PartError},
    dom::require_one_declaration,
    translation::Translator,
};

/// The result of evaluating a binding.
pub(super) struct Evaluated {
    pub(super) shown: Shown,
    /// Whether the value is a number or null, which a control that is bound
    /// both ways has to know.
    pub(super) numeric: bool,
}

impl BindingDef {
    pub(super) fn evaluate<'s>(
        &self,
        scope: &dyn Scope<'s>,
        formatters: &Formatters,
        translator: Option<&dyn Translator>,
    ) -> Result<Evaluated, PartError> {
        match &self.code {
            Code::Template(template) => {
                let mut text = String::new();
                template.render_parts(scope, formatters, &mut text, translator)?;
                Ok(Evaluated {
                    shown: Some(text),
                    numeric: false,
                })
            }
            Code::Expression(expression) => self
                .evaluate_expression(expression, scope, formatters, translator)
                .map_err(|error| PartError { part: 0, error }),
            Code::Broken => Ok(self.failed()),
        }
    }

    fn evaluate_expression<'s>(
        &self,
        expression: &Expression,
        scope: &dyn Scope<'s>,
        formatters: &Formatters,
        translator: Option<&dyn Translator>,
    ) -> Result<Evaluated, EvalError> {
        let value = expression.evaluate(scope, formatters, translator)?;
        Ok(Evaluated {
            shown: self.role.shown(&value)?,
            numeric: matches!(value, Value::Number(_) | Value::Null),
        })
    }

    /// What a binding shows if it fails: an empty text, or that what it sets
    /// is removed, off, left out or hidden.
    pub(super) fn failed(&self) -> Evaluated {
        let has_text = matches!(self.role, Role::Text | Role::TwoWay(ControlProperty::Value));
        Evaluated {
            shown: has_text.then(String::new),
            numeric: false,
        }
    }
}

impl Role {
    /// What the value of an expression shows as in this role.
    fn shown(&self, value: &Value<'_>) -> Result<Shown, EvalError> {
        let on = |on: bool| on.then(String::new);
        let text = || {
            let mut text = String::new();
            value.to_text(&mut text).map(|()| text)
        };
        Ok(match (self, value) {
            (Role::Class(_) | Role::Show, _) => on(value.truthy()),
            (Role::TwoWay(ControlProperty::Checkbox), Value::Bool(checked)) => on(*checked),
            (Role::TwoWay(ControlProperty::Checkbox), Value::Null) => None,
            (Role::TwoWay(ControlProperty::Checkbox), _) => {
                return Err(EvalError::wrong_type(format!(
                    "`data-checked` on a checkbox reads a boolean, not {}",
                    value.describe()
                )));
            }
            (Role::TwoWay(ControlProperty::Radio), Value::Null) => None,
            (Role::TwoWay(_), _) => Some(text()?),
            (_, Value::Null | Value::Bool(false)) => None,
            (Role::Style(property), _) => {
                let text = text()?;
                require_one_declaration(&format!("{property}: {text}"))
                    .map_err(EvalError::wrong_type)?;
                Some(text)
            }
            (_, Value::Bool(true)) => Some(String::new()),
            _ => Some(text()?),
        })
    }
}
