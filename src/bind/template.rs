//! Text templates: text with `{{expression}}` parts.

use super::{EvalError, Expression, ExpressionError, Formatters, Scope};
use crate::{limits::MAX_BOUND_TEXT_BYTES, translation::Translator};

/// Text with `{{expression}}` parts.
#[derive(Clone, Debug)]
pub struct Template {
    parts: Vec<Part>,
    names: Vec<Box<str>>,
}

#[derive(Clone, Debug)]
enum Part {
    Text(Box<str>),
    Expression {
        /// The byte offset of the expression in the source, after the `{{`.
        offset: usize,
        expression: Expression,
    },
}

/// A failure of one of the expressions of a template.
pub(super) struct PartError {
    /// Which expression failed, counted from 0.
    pub(super) part: usize,
    pub(super) error: EvalError,
}

impl Template {
    /// Parses a template. `None` if `source` has no `{{`. Each part ends at
    /// the first `}}` outside of a string literal. The offset of an error is
    /// one in `source`.
    pub fn parse(source: &str) -> Result<Option<Template>, ExpressionError> {
        if !source.contains("{{") {
            return Ok(None);
        }
        let mut parts = Vec::new();
        let mut rest = 0;
        while let Some(found) = source[rest..].find("{{") {
            let open = rest + found;
            if open > rest {
                parts.push(Part::Text(source[rest..open].into()));
            }
            let offset = open + 2;
            let Some(length) = expression_length(&source[offset..]) else {
                return Err(ExpressionError::new(open, "`{{` has no `}}`"));
            };
            let expression = Expression::parse(&source[offset..offset + length])
                .map_err(|error| ExpressionError::new(offset + error.offset, error.message))?;
            parts.push(Part::Expression { offset, expression });
            rest = offset + length + 2;
        }
        if rest < source.len() {
            parts.push(Part::Text(source[rest..].into()));
        }
        let mut names: Vec<Box<str>> = Vec::new();
        for name in expressions(&parts).flat_map(|(_, part)| part.names()) {
            if !names.iter().any(|known| &**known == name) {
                names.push(name.into());
            }
        }
        Ok(Some(Template { parts, names }))
    }

    /// Appends the text to `out`: the literal text, and each part's value
    /// as [`Value::to_text`](super::Value::to_text) gives it. Text longer
    /// than [`MAX_BOUND_TEXT_BYTES`] is an error of kind
    /// [`EvalErrorKind::Limit`](super::EvalErrorKind::Limit). On an error,
    /// `out` is left as it was.
    pub fn render<'a>(
        &self,
        scope: &dyn Scope<'a>,
        formatters: &Formatters,
        out: &mut String,
        translator: Option<&dyn Translator>,
    ) -> Result<(), EvalError> {
        self.render_parts(scope, formatters, out, translator)
            .map_err(|failure| failure.error)
    }

    /// [`render`](Self::render), with an error that says which expression
    /// failed. A text that gets too long fails at the last expression before
    /// that.
    pub(super) fn render_parts<'a>(
        &self,
        scope: &dyn Scope<'a>,
        formatters: &Formatters,
        out: &mut String,
        translator: Option<&dyn Translator>,
    ) -> Result<(), PartError> {
        let start = out.len();
        let mut expressions: usize = 0;
        let result = self.parts.iter().try_for_each(|part| {
            match part {
                Part::Text(text) => out.push_str(text),
                Part::Expression { expression, .. } => {
                    expressions += 1;
                    expression
                        .evaluate(scope, formatters, translator)
                        .and_then(|value| value.to_text(out))
                        .map_err(|error| PartError {
                            part: expressions - 1,
                            error,
                        })?;
                }
            }
            if out.len() - start > MAX_BOUND_TEXT_BYTES {
                return Err(PartError {
                    part: expressions.saturating_sub(1),
                    error: EvalError::too_long(),
                });
            }
            Ok(())
        });
        if result.is_err() {
            out.truncate(start);
        }
        result
    }

    /// The names the parts read from their scope, each once.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|name| &**name)
    }

    /// The parts' expressions, each with the byte offset in the source of
    /// its text after the `{{`.
    pub fn expressions(&self) -> impl Iterator<Item = (usize, &Expression)> {
        expressions(&self.parts)
    }
}

/// The expressions among `parts`, each with its byte offset.
fn expressions(parts: &[Part]) -> impl Iterator<Item = (usize, &Expression)> {
    parts.iter().filter_map(|part| match part {
        Part::Expression { offset, expression } => Some((*offset, expression)),
        Part::Text(_) => None,
    })
}

/// The byte offsets of the `{{` that open the parts of the template
/// `source`, as [`Template::parse`] finds them. One without a `}}` is the
/// last.
pub(crate) fn openings(source: &str) -> impl Iterator<Item = usize> + '_ {
    let mut rest = Some(0);
    std::iter::from_fn(move || {
        let from = rest?;
        let open = from + source[from..].find("{{")?;
        rest = expression_length(&source[open + 2..]).map(|length| open + 2 + length + 2);
        Some(open)
    })
}

/// The length of the expression at the start of `source`, up to the first
/// `}}` outside a string literal.
fn expression_length(source: &str) -> Option<usize> {
    let mut quote = None;
    let mut chars = source.char_indices();
    while let Some((index, c)) = chars.next() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) if c == '\\' => {
                chars.next();
            }
            Some(_) => {}
            None if c == '\'' || c == '"' => quote = Some(c),
            None if source[index..].starts_with("}}") => return Some(index),
            None => {}
        }
    }
    None
}
