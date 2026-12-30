//! Expressions that are paths: a name, then `.field` and `[index]` steps.
//!
//! A path can be written to, which two-way bindings do. And if the value of
//! an expression is a list that a path leads to, the list can be read again
//! without evaluating the expression, which loops do.

use super::{
    EvalError, Expression, Formatters, Scope, Translator, Value,
    node::{Node, NodeIndex},
};

/// A step of the path of [`Expression::writable_path`].
pub(in crate::bind) enum PathStep<'e> {
    /// `.field`, also `.0`.
    Field(&'e str),
    /// `[index]`, for [`Expression::evaluate_step`].
    Index(NodeIndex),
}

/// The way from a scope to the list that an expression gave.
///
/// It leads to the list again even if a formatter or a condition chose it,
/// without running them. It is empty if the expression gave no list.
#[derive(Default)]
pub(in crate::bind) struct ListPath(Vec<ListStep>);

enum ListStep {
    /// The name of this [`Node::Name`].
    Name(NodeIndex),
    /// The field of this [`Node::Field`].
    Field(NodeIndex),
    /// An index, as it was evaluated.
    Index(Value<'static>),
    /// What a formatter returned, which borrows nothing from the data.
    Formatted(Value<'static>),
}

impl ListPath {
    pub(super) fn push_name(&mut self, node: NodeIndex) {
        self.0.push(ListStep::Name(node));
    }

    pub(super) fn push_field(&mut self, node: NodeIndex) {
        self.0.push(ListStep::Field(node));
    }

    pub(super) fn push_index(&mut self, key: Value<'_>) {
        let key = match key {
            Value::String(text) => Value::String(text.into_owned().into()),
            Value::Number(number) => Value::Number(number),
            // Any other key is an error, except on null, which leads to no list.
            _ => return,
        };
        self.0.push(ListStep::Index(key));
    }

    pub(super) fn push_formatted(&mut self, value: &Value<'static>) {
        if matches!(value, Value::Data(_)) {
            self.0.push(ListStep::Formatted(value.clone()));
        }
    }
}

impl Expression {
    /// Evaluates the expression as [`evaluate`](Self::evaluate) does, and
    /// records in `path` how to reach the list it gives. `path` is empty
    /// afterwards if it gives no list.
    pub(in crate::bind) fn evaluate_list<'a>(
        &self,
        scope: &dyn Scope<'a>,
        formatters: &Formatters,
        translator: Option<&dyn Translator>,
        path: &mut ListPath,
    ) -> Result<Value<'a>, EvalError> {
        path.0.clear();
        let result = self
            .evaluator(scope, formatters, translator)
            .traced(self.root, Some(path));
        if !matches!(&result, Ok(value) if value.len().is_some()) {
            path.0.clear();
        }
        result
    }

    /// The list that `path` leads to in `scope`. `None` if a step leads
    /// nowhere, as the data can have changed.
    pub(in crate::bind) fn borrow_list<'a>(
        &self,
        scope: &dyn Scope<'a>,
        path: &ListPath,
    ) -> Option<Value<'a>> {
        let mut value = Value::Null;
        for step in &path.0 {
            value = match step {
                ListStep::Name(node) => {
                    let Node::Name(name) = &self.nodes[*node as usize] else {
                        return None;
                    };
                    scope.get(name)?
                }
                ListStep::Field(node) => {
                    let Node::Field(_, name) = &self.nodes[*node as usize] else {
                        return None;
                    };
                    value.field(name).ok()?
                }
                ListStep::Index(key) => value.index(key).ok()?,
                ListStep::Formatted(data) => data.clone(),
            };
        }
        Some(value)
    }

    /// The name and the steps of a path. `None` for any other expression,
    /// and for a path that calls `t()` in an index.
    pub(in crate::bind) fn writable_path(&self) -> Option<(&str, Vec<PathStep<'_>>)> {
        if self.translates() {
            return None;
        }
        let mut steps = Vec::new();
        let mut node = self.root;
        loop {
            match &self.nodes[node as usize] {
                Node::Name(name) => {
                    steps.reverse();
                    return Some((name, steps));
                }
                Node::Field(base, name) => {
                    steps.push(PathStep::Field(name));
                    node = *base;
                }
                Node::Index(base, index) => {
                    steps.push(PathStep::Index(*index));
                    node = *base;
                }
                _ => return None,
            }
        }
    }

    /// The value of the index `step` of a [`PathStep::Index`].
    pub(in crate::bind) fn evaluate_step<'a>(
        &self,
        step: NodeIndex,
        scope: &dyn Scope<'a>,
        formatters: &Formatters,
    ) -> Result<Value<'a>, EvalError> {
        self.evaluator(scope, formatters, None).value(step)
    }
}
