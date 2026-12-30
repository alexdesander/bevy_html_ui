//! The values that expressions compute with, and how reflected data reads
//! as them.

use std::{borrow::Cow, fmt::Write};

use bevy_reflect::{PartialReflect, ReflectRef, enums::VariantType};

use super::{
    EvalError, EvalErrorKind, Number,
    reflect::{self, Sequence},
};
use crate::limits::MAX_BOUND_TEXT_BYTES;

/// The names an expression reads, and what they stand for.
pub trait Scope<'a> {
    /// The value of `name`, or `None` if the scope does not know it.
    fn get(&self, name: &str) -> Option<Value<'a>>;
}

/// A value that an expression computes or that reflected data holds.
#[derive(Clone, Debug)]
pub enum Value<'a> {
    /// `null`, and `Option::None`.
    Null,
    /// A boolean.
    Bool(bool),
    /// A number.
    Number(Number),
    /// A string.
    String(Cow<'a, str>),
    /// Reflected data that is not one of the above: a struct, a tuple, a
    /// list, an array, a map, a set, an enum in a variant with fields, or
    /// an opaque value.
    Data(&'a dyn PartialReflect),
}

impl<'a> Value<'a> {
    /// Reads reflected data: integers, floats, `bool`, `String`, `SmolStr`,
    /// `&'static str` and `Cow<'static, str>` become what they hold,
    /// `Option` its content or [`Value::Null`], an enum in a variant
    /// without fields the variant's name, and anything else
    /// [`Value::Data`].
    pub fn from_reflect(mut value: &'a dyn PartialReflect) -> Value<'a> {
        // A loop, not recursion: `Option`s may nest.
        loop {
            if let Some(number) = reflect::number(value) {
                return Value::Number(number);
            }
            if let Some(&boolean) = value.try_downcast_ref::<bool>() {
                return Value::Bool(boolean);
            }
            if let Some(string) = reflect::string(value) {
                return Value::String(Cow::Borrowed(string));
            }
            let ReflectRef::Enum(variant) = value.reflect_ref() else {
                return Value::Data(value);
            };
            if reflect::is_option(value.reflect_type_path()) {
                match variant.field_at(0) {
                    Some(inner) if variant.variant_name() == "Some" => value = inner,
                    _ => return Value::Null,
                }
            } else if variant.field_len() == 0 {
                return Value::String(Cow::Borrowed(variant.variant_name()));
            } else {
                return Value::Data(value);
            }
        }
    }

    /// Whether the value counts as true. Everything does but `false`, null, 0,
    /// NaN, the empty string and an empty list or array.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(value) => *value,
            Value::Number(number) => {
                let value = number.value();
                value != 0.0 && !value.is_nan()
            }
            Value::String(string) => !string.is_empty(),
            Value::Data(_) => self.len() != Some(0),
        }
    }

    /// Appends the value as text to `out`. Null has an empty text, a boolean
    /// shows as `true` or `false`, and a number as [`Number`] describes.
    ///
    /// Reflected data has no text, which is an error of kind
    /// [`EvalErrorKind::Type`]. A text longer than [`MAX_BOUND_TEXT_BYTES`] is
    /// one of kind [`EvalErrorKind::Limit`]. An error leaves `out` as it was.
    pub fn to_text(&self, out: &mut String) -> Result<(), EvalError> {
        match self {
            Value::Null => {}
            Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            // The text of a number is far below the limit.
            Value::Number(number) => {
                let _ = write!(out, "{number}");
            }
            Value::String(string) => {
                if string.len() > MAX_BOUND_TEXT_BYTES {
                    return Err(EvalError::too_long());
                }
                out.push_str(string);
            }
            Value::Data(data) => {
                let message = format!("{} has no text", reflect::describe(*data));
                return Err(EvalError::wrong_type(message));
            }
        }
        Ok(())
    }

    fn sequence(&self) -> Option<Sequence<'a>> {
        match self {
            Value::Data(data) => Sequence::of(*data),
            _ => None,
        }
    }

    /// The items of a list or an array, as values. `None` for anything else.
    pub fn list(&self) -> Option<impl Iterator<Item = Value<'a>> + use<'a>> {
        let sequence = self.sequence()?;
        Some(
            (0..sequence.len())
                .map(move |index| sequence.get(index).map_or(Value::Null, Value::from_reflect)),
        )
    }

    /// The item at `index` of a list or an array, as reflected data.
    pub(super) fn entry(&self, index: usize) -> Option<&'a dyn PartialReflect> {
        self.sequence()?.get(index)
    }

    /// The number of items of a list or an array. `None` for anything else.
    #[expect(clippy::len_without_is_empty, reason = "not every value has a length")]
    pub fn len(&self) -> Option<usize> {
        self.sequence().map(Sequence::len)
    }

    /// What kind of value this is, for messages.
    pub(super) fn describe(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "a boolean",
            Value::Number(_) => "a number",
            Value::String(_) => "a string",
            Value::Data(data) => reflect::describe(*data),
        }
    }

    /// What `value[key]` reads: an item of a list or an array, or the value at
    /// a key of a map. It is null past the end and for a missing key. Any
    /// index of null is null.
    pub(super) fn index(&self, key: &Value<'_>) -> Result<Value<'a>, EvalError> {
        if matches!(self, Value::Null) {
            return Ok(Value::Null);
        }
        let found = if let Some(sequence) = self.sequence() {
            list_index(key)?.and_then(|index| sequence.get(index))
        } else if let Value::Data(data) = self
            && let ReflectRef::Map(map) = data.reflect_ref()
        {
            reflect::map_get(map, key)?
        } else {
            let message = format!("{} cannot be indexed", self.describe());
            return Err(EvalError::wrong_type(message));
        };
        Ok(found.map_or(Value::Null, Value::from_reflect))
    }

    /// What `value.name` reads: a field of a struct or of an enum's variant,
    /// or, for a number, of a tuple or a tuple struct. A field of a variant
    /// that is not the active one is null, and so is any field of null.
    pub(super) fn field(&self, name: &str) -> Result<Value<'a>, EvalError> {
        if matches!(self, Value::Null) {
            return Ok(Value::Null);
        }
        let Value::Data(data) = self else {
            return Err(EvalError::wrong_type(format!(
                "{} has no field `{name}`",
                self.describe()
            )));
        };
        let index = name.parse::<usize>().ok();
        let found = match data.reflect_ref() {
            ReflectRef::Struct(value) => value.field(name),
            ReflectRef::TupleStruct(value) => index.and_then(|index| value.field(index)),
            ReflectRef::Tuple(value) => index.and_then(|index| value.field(index)),
            ReflectRef::Enum(value) => {
                let found = match index {
                    Some(index) if value.variant_type() == VariantType::Tuple => {
                        value.field_at(index)
                    }
                    _ => value.field(name),
                };
                if found.is_none() && reflect::any_variant_has(value, name, index) {
                    return Ok(Value::Null);
                }
                found
            }
            _ => {
                return Err(EvalError::wrong_type(format!(
                    "{} has no fields: `{name}`",
                    reflect::describe(*data)
                )));
            }
        };
        found.map(Value::from_reflect).ok_or_else(|| {
            EvalError::new(
                EvalErrorKind::UnknownField,
                format!("{} has no field `{name}`", data.reflect_type_path()),
            )
        })
    }
}

/// `key` as an index into a list. `None` for an integer that no list is long
/// enough for.
fn list_index(key: &Value<'_>) -> Result<Option<usize>, EvalError> {
    let Value::Number(number) = key else {
        return Err(EvalError::wrong_type(format!(
            "a list is indexed by an integer, not {}",
            key.describe()
        )));
    };
    match number.integer() {
        Some(index) => Ok(usize::try_from(index).ok()),
        None if number.value().fract() == 0.0 => Ok(None),
        None => {
            let message = format!("{number} is not an integer index");
            Err(EvalError::wrong_type(message))
        }
    }
}

/// `==`: the same type and value, null equal only to null. Comparing two
/// pieces of reflected data is an error of kind [`EvalErrorKind::Type`].
pub(super) fn strictly_equal(a: &Value<'_>, b: &Value<'_>) -> Result<bool, EvalError> {
    Ok(match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a.value() == b.value(),
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Data(_), Value::Data(_)) => {
            return Err(EvalError::wrong_type(format!(
                "{} and {} cannot be compared",
                a.describe(),
                b.describe()
            )));
        }
        _ => false,
    })
}
