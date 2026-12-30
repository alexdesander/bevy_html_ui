//! Two-way bindings: `data-value` and `data-checked` show the data in a
//! control, and the control writes its value back into the data.
//!
//! 1. An update of the bindings shows the data in the control (`control`).
//! 2. An `input` event at the control queues a [`Write`] (`queue`): the
//!    value of the control and the path to where it goes.
//! 3. The game takes the queued writes and applies them with
//!    [`Write::apply`]. The write walks its path into the reflected data
//!    (`path`) and converts the value to the type it finds there (`convert`).

pub(super) mod control;
mod convert;
mod path;
mod queue;
#[cfg(test)]
mod tests;

pub(super) use queue::Writes;

use std::fmt;

use bevy_reflect::{PartialReflect, TypeInfo};

use crate::{Location, NodeId};

/// A value a two-way bound control wrote: queued at its `input` event, taken
/// with [`Document::take_writes`](crate::Document::take_writes) and applied
/// to the data of its source with [`Write::apply`].
#[derive(Clone, Debug, PartialEq)]
pub struct Write {
    source: Box<str>,
    path: Vec<Step>,
    value: WriteValue,
    /// Where the path is in the HTML source.
    location: Location,
    /// The control.
    node: NodeId,
}

/// A step of a write's path below its source.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    /// A field by name, or by number of a tuple, tuple struct or tuple
    /// variant.
    Field(Box<str>),
    /// An index of a list or an array, or a key of a map.
    Index(Key),
}

/// An index or a map key.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Key {
    Integer(i128),
    Text(Box<str>),
}

/// What a control writes.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum WriteValue {
    /// The value of a range.
    Number(f64),
    /// Whether a checkbox is checked.
    Bool(bool),
    /// The value of a radio or a select.
    Text(String),
    /// The text of a text field. If it goes into a number and does not read
    /// as one, it is unfinished rather than wrong.
    Typed(String),
}

/// Why a [`Write`] was not applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteError {
    /// What kind of failure.
    pub kind: WriteErrorKind,
    /// What went wrong.
    pub message: String,
}

/// What kind of failure a [`WriteError`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WriteErrorKind {
    /// The source has no value.
    NoSource,
    /// The path leads nowhere: an unknown field, an index past the end, a
    /// missing map key, a `None` on the way, or an index that fails.
    Path,
    /// The value does not convert to the field's type.
    Type,
    /// A number that is not integral, or out of the field's range.
    Range,
    /// A name that is no unit variant of the field's enum.
    Variant,
    /// A text field's text that does not read as a number yet, such as
    /// `""`, `1.` or `-`: not written and not reported.
    Unfinished,
}

impl WriteError {
    pub(super) fn new(kind: WriteErrorKind, message: impl Into<String>) -> WriteError {
        WriteError {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for WriteError {}

impl Write {
    pub(super) fn new(
        source: &str,
        path: Vec<Step>,
        value: WriteValue,
        location: Location,
        node: NodeId,
    ) -> Write {
        Write {
            source: source.into(),
            path,
            value,
            location,
            node,
        }
    }

    /// The name of the source written to.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Writes the value into `root`, the source's data: walks the path
    /// (through `Some`), then converts the value to the field's type.
    ///
    /// - A number goes into any integer type (integral and in range) or
    ///   float.
    /// - Text goes into `String`, `SmolStr` or `Cow<str>`, or into a unit
    ///   variant of an enum by name.
    /// - A checkbox's boolean goes into `bool`.
    /// - Anything goes into an `Option<T>` as into `T`.
    /// - A text field's text and a radio's or select's value read as a
    ///   number for a number field, and as `true` or `false` for a `bool`.
    ///
    /// On an error, `root` is left as it was.
    pub fn apply(&self, root: &mut dyn PartialReflect) -> Result<(), WriteError> {
        let target = path::walk_mut(root, &self.path)?;
        let value = convert::to_type(type_info(target)?, &self.value)?;
        target
            .try_apply(&*value)
            .map_err(|error| WriteError::new(WriteErrorKind::Type, error.to_string()))
    }

    /// What [`apply`](Self::apply) would do to `root`, without doing it:
    /// whether it changes the value there, or its error.
    #[cfg(any(test, feature = "plugin"))]
    pub(crate) fn check(&self, root: &dyn PartialReflect) -> Result<bool, WriteError> {
        let target = path::walk(root, &self.path)?;
        let value = convert::to_type(type_info(target)?, &self.value)?;
        Ok(value.reflect_partial_eq(target) != Some(true))
    }

    /// The source and the path as text, for messages.
    fn path_text(&self) -> String {
        let mut text = self.source.to_string();
        for step in &self.path {
            match step {
                Step::Field(name) => {
                    text.push('.');
                    text.push_str(name);
                }
                Step::Index(key) => text.push_str(&format!("[{key}]")),
            }
        }
        text
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Integer(index) => write!(f, "{index}"),
            Key::Text(key) => write!(f, "{key:?}"),
        }
    }
}

fn type_info(value: &dyn PartialReflect) -> Result<&'static TypeInfo, WriteError> {
    value
        .get_represented_type_info()
        .ok_or_else(|| no_type_info(value.reflect_type_path()))
}

fn no_type_info(type_path: &str) -> WriteError {
    WriteError::new(
        WriteErrorKind::Type,
        format!("`{type_path}` has no type information"),
    )
}
