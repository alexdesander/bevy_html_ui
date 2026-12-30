//! Why an expression does not parse or does not evaluate.

use std::fmt;

use crate::limits::MAX_BOUND_TEXT_BYTES;

/// An expression that does not parse: where and why.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExpressionError {
    /// The byte offset in the source text of the token at fault, or of its
    /// end if the expression ends too early.
    pub offset: usize,
    /// What is wrong.
    pub message: String,
}

impl ExpressionError {
    pub(in crate::bind) fn new(offset: usize, message: impl Into<String>) -> ExpressionError {
        ExpressionError {
            offset,
            message: message.into(),
        }
    }
}

impl fmt::Display for ExpressionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at byte {})", self.message, self.offset)
    }
}

impl std::error::Error for ExpressionError {}

/// What kind of failure an [`EvalError`] is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum EvalErrorKind {
    /// A name the scope does not know.
    UnknownName,
    /// A field that the data's type does not have.
    UnknownField,
    /// A value of the wrong type for what is done with it.
    Type,
    /// A formatter that does not exist, that gets the wrong number of
    /// arguments, or that fails.
    Formatter,
    /// A translation call without a translator.
    NoTranslator,
    /// A translation call that the translator has no text for.
    Translation,
    /// Something that should be a list and is not.
    NotAList,
    /// A result over one of the [`limits`](crate::limits).
    Limit,
}

/// An evaluation that failed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EvalError {
    /// What kind of failure.
    pub kind: EvalErrorKind,
    /// What went wrong.
    pub message: String,
}

impl EvalError {
    pub(in crate::bind) fn new(kind: EvalErrorKind, message: impl Into<String>) -> EvalError {
        EvalError {
            kind,
            message: message.into(),
        }
    }

    /// An error of kind [`EvalErrorKind::Type`].
    pub(in crate::bind) fn wrong_type(message: impl Into<String>) -> EvalError {
        EvalError::new(EvalErrorKind::Type, message)
    }

    /// The error for a text over [`MAX_BOUND_TEXT_BYTES`].
    pub(in crate::bind) fn too_long() -> EvalError {
        EvalError::new(
            EvalErrorKind::Limit,
            format!("the text is longer than {MAX_BOUND_TEXT_BYTES} bytes"),
        )
    }
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for EvalError {}
