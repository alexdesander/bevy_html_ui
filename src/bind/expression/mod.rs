//! Expressions: their text is parsed once into nodes, which are then
//! evaluated against a [`Scope`] as often as needed.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `token` | from text to tokens |
//! | `parse` | from tokens to nodes, with the grammar |
//! | `node` | the nodes and the operators |
//! | `evaluate` | from nodes to a value |
//! | `path` | expressions that are paths: written to, or read again |
//! | `error` | why parsing or evaluating fails |

mod error;
mod evaluate;
mod node;
mod parse;
mod path;
mod token;

pub use error::{EvalError, EvalErrorKind, ExpressionError};
pub(super) use path::{ListPath, PathStep};

use super::{Formatters, Scope, Value};
use crate::translation::Translator;
use evaluate::Evaluator;
use node::{Node, NodeIndex};

/// A parsed expression. The [module](super) describes the language.
#[derive(Clone, Debug)]
pub struct Expression {
    nodes: Vec<Node>,
    root: NodeIndex,
    names: Vec<Box<str>>,
    /// The byte offset of the first `t()` call.
    pub(super) translation_offset: Option<usize>,
}

impl Expression {
    /// Parses an expression.
    pub fn parse(source: &str) -> Result<Expression, ExpressionError> {
        parse::parse(source)
    }

    /// The names the expression reads from its scope, each once.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|name| &**name)
    }

    /// Whether the expression contains a `t()` call.
    pub fn translates(&self) -> bool {
        self.translation_offset.is_some()
    }

    /// Evaluates the expression, reading names from `scope`, calling
    /// `formatters` and translating `t()` calls with `translator`.
    pub fn evaluate<'a>(
        &self,
        scope: &dyn Scope<'a>,
        formatters: &Formatters,
        translator: Option<&dyn Translator>,
    ) -> Result<Value<'a>, EvalError> {
        self.evaluator(scope, formatters, translator)
            .value(self.root)
    }

    fn evaluator<'e, 'a>(
        &'e self,
        scope: &'e dyn Scope<'a>,
        formatters: &'e Formatters,
        translator: Option<&'e dyn Translator>,
    ) -> Evaluator<'e, 'a> {
        Evaluator {
            nodes: &self.nodes,
            scope,
            formatters,
            translator,
        }
    }
}
