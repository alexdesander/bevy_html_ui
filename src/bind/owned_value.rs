//! Values that outlive the data they were read from.

use bevy_reflect::PartialReflect;

use super::{Number, Value};

/// A [`Value`] that owns what it holds, as an action's arguments do: they
/// outlive the sources they were read from.
#[derive(Debug)]
pub enum OwnedValue {
    /// `null`.
    Null,
    /// A boolean.
    Bool(bool),
    /// A number.
    Number(Number),
    /// A string.
    String(String),
    /// A copy of reflected data.
    Data(Box<dyn PartialReflect>),
}

impl OwnedValue {
    /// A copy of `value`. Reflected data is copied with `reflect_clone`. If
    /// that fails, the copy is a dynamic value. `None` for data that can be
    /// copied neither way.
    pub fn of(value: &Value<'_>) -> Option<OwnedValue> {
        Some(match value {
            Value::Null => OwnedValue::Null,
            Value::Bool(value) => OwnedValue::Bool(*value),
            Value::Number(number) => OwnedValue::Number(*number),
            Value::String(text) => OwnedValue::String(text.to_string()),
            Value::Data(data) => OwnedValue::Data(match data.reflect_clone() {
                Ok(copy) => copy.into_partial_reflect(),
                Err(_) => data.to_dynamic().ok()?,
            }),
        })
    }
}

impl PartialEq for OwnedValue {
    /// Data compares with `reflect_partial_eq`, and is unequal where that
    /// cannot tell.
    fn eq(&self, other: &OwnedValue) -> bool {
        match (self, other) {
            (OwnedValue::Null, OwnedValue::Null) => true,
            (OwnedValue::Bool(a), OwnedValue::Bool(b)) => a == b,
            (OwnedValue::Number(a), OwnedValue::Number(b)) => a.value() == b.value(),
            (OwnedValue::String(a), OwnedValue::String(b)) => a == b,
            (OwnedValue::Data(a), OwnedValue::Data(b)) => a.reflect_partial_eq(&**b) == Some(true),
            _ => false,
        }
    }
}
