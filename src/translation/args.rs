//! The named values that a message is formatted with.

use std::collections::BTreeMap;

use smol_str::SmolStr;

/// Named values supplied to one message and its references.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args(BTreeMap<SmolStr, ArgValue>);

impl Args {
    /// Starts an empty argument list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets an argument by name, without the leading `$`.
    pub fn set(mut self, name: &str, value: impl Into<ArgValue>) -> Self {
        self.insert(name, value);
        self
    }

    /// Inserts or replaces an argument.
    pub fn insert(&mut self, name: &str, value: impl Into<ArgValue>) {
        self.0.insert(name.into(), value.into());
    }

    /// Iterates over names and values.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ArgValue)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }
}

/// A message argument. Numbers reach the translator before any display rounding.
#[derive(Clone, Debug, PartialEq)]
pub enum ArgValue {
    /// Literal text.
    String(SmolStr),
    /// True or false. Fluent takes it as the string `true` or `false`.
    Bool(bool),
    /// An integer that an `f64` holds exactly.
    Int(i64),
    /// A floating-point number, also used for integers outside ±2^53.
    Float(f64),
}

impl From<&str> for ArgValue {
    fn from(s: &str) -> Self {
        Self::String(s.into())
    }
}

impl From<String> for ArgValue {
    fn from(s: String) -> Self {
        Self::String(s.into())
    }
}

impl From<bool> for ArgValue {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<f32> for ArgValue {
    fn from(n: f32) -> Self {
        Self::Float(n.into())
    }
}

impl From<f64> for ArgValue {
    fn from(n: f64) -> Self {
        Self::Float(n)
    }
}

macro_rules! integer_args {
    ($($ty:ty),*) => {$(
        impl From<$ty> for ArgValue {
            fn from(n: $ty) -> Self {
                match i64::try_from(n) {
                    Ok(i) if i.unsigned_abs() <= 1 << 53 => Self::Int(i),
                    _ => Self::Float(n as f64),
                }
            }
        }
    )*};
}

integer_args!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize
);
