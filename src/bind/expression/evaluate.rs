//! Computes the value of an expression from its nodes.

use std::{borrow::Cow, cmp::Ordering};

use super::{
    EvalError, EvalErrorKind,
    node::{Binary, Node, NodeIndex, TranslateArgument, Unary},
    path::ListPath,
};
use crate::{
    bind::{Formatters, Number, Scope, Value, value::strictly_equal},
    limits::{MAX_BOUND_TEXT_BYTES, MAX_FORMATTER_ARGUMENTS},
    translation::{Args, Translator},
};

/// What the nodes of an expression are evaluated with.
pub(super) struct Evaluator<'e, 'a> {
    pub(super) nodes: &'e [Node],
    pub(super) scope: &'e dyn Scope<'a>,
    pub(super) formatters: &'e Formatters,
    pub(super) translator: Option<&'e dyn Translator>,
}

impl<'a> Evaluator<'_, 'a> {
    /// The value of `node`.
    pub(super) fn value(&self, node: NodeIndex) -> Result<Value<'a>, EvalError> {
        self.traced(node, None)
    }

    /// The value of `node`. If it is reached by a path, `path` gets the
    /// steps that lead to it.
    pub(super) fn traced(
        &self,
        node: NodeIndex,
        mut path: Option<&mut ListPath>,
    ) -> Result<Value<'a>, EvalError> {
        Ok(match &self.nodes[node as usize] {
            Node::Null => Value::Null,
            Node::Bool(value) => Value::Bool(*value),
            Node::Number(value) => Value::Number(Number::from_f64(*value)),
            Node::String(value) => Value::String(Cow::Owned(value.to_string())),
            Node::Name(name) => {
                if let Some(path) = path {
                    path.push_name(node);
                }
                self.scope.get(name).ok_or_else(|| {
                    EvalError::new(EvalErrorKind::UnknownName, format!("there is no `{name}`"))
                })?
            }
            Node::Field(base, name) => {
                let base = self.traced(*base, path.as_deref_mut())?;
                if let Some(path) = path {
                    path.push_field(node);
                }
                base.field(name)?
            }
            Node::Index(base, index) => {
                let base = self.traced(*base, path.as_deref_mut())?;
                let key = self.value(*index)?;
                let value = base.index(&key)?;
                if let Some(path) = path {
                    path.push_index(key);
                }
                value
            }
            Node::Unary(Unary::Not, operand) => Value::Bool(!self.value(*operand)?.truthy()),
            Node::Unary(Unary::Negate, operand) => match self.value(*operand)? {
                Value::Number(number) => Value::Number(Number::from_f64(-number.value())),
                other => {
                    let message = format!("cannot negate {}", other.describe());
                    return Err(EvalError::wrong_type(message));
                }
            },
            Node::Binary(operator, left, right) => self.binary(*operator, *left, *right)?,
            Node::Conditional {
                condition,
                then,
                otherwise,
            } => {
                let holds = self.value(*condition)?.truthy();
                self.traced(if holds { *then } else { *otherwise }, path)?
            }
            Node::Format {
                value,
                formatter,
                arguments,
            } => {
                let value = self.formatted(*value, formatter, arguments)?;
                if let Some(path) = path {
                    path.push_formatted(&value);
                }
                value
            }
            Node::Translate { id, arguments } => self.translated(*id, arguments)?,
        })
    }

    fn binary(
        &self,
        operator: Binary,
        left: NodeIndex,
        right: NodeIndex,
    ) -> Result<Value<'a>, EvalError> {
        let left = self.value(left)?;
        // `&&` and `||` do not always evaluate it.
        let right = || self.value(right);
        match operator {
            Binary::And => Ok(Value::Bool(left.truthy() && right()?.truthy())),
            Binary::Or => Ok(Value::Bool(left.truthy() || right()?.truthy())),
            Binary::Equal => Ok(Value::Bool(strictly_equal(&left, &right()?)?)),
            Binary::NotEqual => Ok(Value::Bool(!strictly_equal(&left, &right()?)?)),
            Binary::Less => compare(operator, &left, &right()?, Ordering::is_lt),
            Binary::LessOrEqual => compare(operator, &left, &right()?, Ordering::is_le),
            Binary::Greater => compare(operator, &left, &right()?, Ordering::is_gt),
            Binary::GreaterOrEqual => compare(operator, &left, &right()?, Ordering::is_ge),
            Binary::Add => add(&left, &right()?),
            Binary::Subtract => arithmetic(operator, &left, &right()?, |a, b| a - b),
            Binary::Multiply => arithmetic(operator, &left, &right()?, |a, b| a * b),
            Binary::Divide => arithmetic(operator, &left, &right()?, |a, b| a / b),
            Binary::Remainder => arithmetic(operator, &left, &right()?, |a, b| a % b),
        }
    }

    /// `value | formatter(arguments)`
    fn formatted(
        &self,
        value: NodeIndex,
        formatter: &str,
        arguments: &[NodeIndex],
    ) -> Result<Value<'static>, EvalError> {
        // The parser bounds the arguments, so they need no allocation.
        let mut values: [Value<'a>; MAX_FORMATTER_ARGUMENTS + 1] =
            std::array::from_fn(|_| Value::Null);
        values[0] = self.value(value)?;
        for (slot, &argument) in values[1..].iter_mut().zip(arguments) {
            *slot = self.value(argument)?;
        }
        self.formatters.call(formatter, &values[..=arguments.len()])
    }

    /// `t(id, arguments)`
    fn translated(
        &self,
        id: NodeIndex,
        arguments: &[TranslateArgument],
    ) -> Result<Value<'a>, EvalError> {
        let translator = self.translator.ok_or_else(|| {
            EvalError::new(EvalErrorKind::NoTranslator, "`t()` needs a translator")
        })?;
        let Value::String(id) = self.value(id)? else {
            return Err(EvalError::wrong_type("`t()` needs a string message ID"));
        };
        let mut args = Args::new();
        for TranslateArgument {
            name,
            value,
            offset,
        } in arguments
        {
            match self.value(*value)? {
                Value::String(text) => args.insert(name, text.as_ref()),
                Value::Bool(value) => args.insert(name, value),
                Value::Number(number) => args.insert(name, number.value()),
                other => {
                    return Err(EvalError::wrong_type(format!(
                        "`t()` argument `{name}` at byte {offset} cannot be {}",
                        other.describe()
                    )));
                }
            }
        }
        let text = translator
            .translate(&id, &args)
            .map_err(|error| EvalError::new(EvalErrorKind::Translation, error.to_string()))?;
        bounded_text(text)
    }
}

/// `left + right`: joins them as text if either is a string.
fn add<'a>(left: &Value<'a>, right: &Value<'a>) -> Result<Value<'a>, EvalError> {
    if !matches!(left, Value::String(_)) && !matches!(right, Value::String(_)) {
        return arithmetic(Binary::Add, left, right, |a, b| a + b);
    }
    let mut joined = String::new();
    left.to_text(&mut joined)?;
    right.to_text(&mut joined)?;
    bounded_text(joined)
}

fn arithmetic<'a>(
    operator: Binary,
    left: &Value<'_>,
    right: &Value<'_>,
    compute: impl Fn(f64, f64) -> f64,
) -> Result<Value<'a>, EvalError> {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => {
            let result = compute(a.value(), b.value());
            Ok(Value::Number(Number::from_f64(result)))
        }
        _ => Err(mismatch(operator, left, right)),
    }
}

/// Whether the order of `left` and `right` satisfies `holds`. NaN has no
/// order, so nothing holds for it.
fn compare<'a>(
    operator: Binary,
    left: &Value<'_>,
    right: &Value<'_>,
    holds: impl Fn(Ordering) -> bool,
) -> Result<Value<'a>, EvalError> {
    let ordering = match (left, right) {
        (Value::Number(a), Value::Number(b)) => a.value().partial_cmp(&b.value()),
        (Value::String(a), Value::String(b)) => Some(a.cmp(b)),
        _ => return Err(mismatch(operator, left, right)),
    };
    Ok(Value::Bool(ordering.is_some_and(holds)))
}

/// The error for operands that `operator` does not apply to.
fn mismatch(operator: Binary, left: &Value<'_>, right: &Value<'_>) -> EvalError {
    EvalError::wrong_type(format!(
        "`{}` does not apply to {} and {}",
        operator.symbol(),
        left.describe(),
        right.describe()
    ))
}

fn bounded_text<'a>(text: String) -> Result<Value<'a>, EvalError> {
    if text.len() > MAX_BOUND_TEXT_BYTES {
        return Err(EvalError::too_long());
    }
    Ok(Value::String(Cow::Owned(text)))
}
