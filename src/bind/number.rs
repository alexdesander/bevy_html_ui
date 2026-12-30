//! Numbers of expressions, and how they show as text.

use std::fmt;

/// A number: its value, and whether it shows as an integer, an `f32` or an
/// `f64`.
///
/// An integer shows exactly. An `f32` or `f64` shows as the shortest text
/// that reads back as the same number of its type, without `.0` if it is
/// integral. A zero shows as `0`, never as `-0`. NaN and the infinities show
/// as `NaN`, `Infinity` and `-Infinity`.
///
/// Arithmetic computes in `f64` and gives an `f64`, so it loses the precision
/// of integers beyond 2^53.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Number(Repr);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Repr {
    Signed(i128),
    Unsigned(u128),
    F32(f32),
    F64(f64),
}

impl Number {
    /// An `f64`.
    pub fn from_f64(value: f64) -> Number {
        Number(Repr::F64(value))
    }

    /// An `f32`.
    pub fn from_f32(value: f32) -> Number {
        Number(Repr::F32(value))
    }

    /// A signed integer.
    pub fn from_i128(value: i128) -> Number {
        Number(Repr::Signed(value))
    }

    /// An unsigned integer.
    pub fn from_u128(value: u128) -> Number {
        Number(Repr::Unsigned(value))
    }

    /// The value as an `f64`.
    pub fn value(self) -> f64 {
        match self.0 {
            Repr::Signed(value) => value as f64,
            Repr::Unsigned(value) => value as f64,
            Repr::F32(value) => f64::from(value),
            Repr::F64(value) => value,
        }
    }

    /// The value as an integer, if it is one that fits an `i128`, exactly
    /// for integers beyond 2^53.
    pub(crate) fn integer(self) -> Option<i128> {
        match self.0 {
            Repr::Signed(value) => Some(value),
            Repr::Unsigned(value) => i128::try_from(value).ok(),
            _ => {
                let value = self.value();
                // The bounds are exact powers of two, so the cast is exact.
                (value.fract() == 0.0 && value.abs() < 2f64.powi(127)).then_some(value as i128)
            }
        }
    }
}

fn write_float(f: &mut fmt::Formatter<'_>, value: f64, shortest: impl fmt::Display) -> fmt::Result {
    if value.is_nan() {
        f.write_str("NaN")
    } else if value == f64::INFINITY {
        f.write_str("Infinity")
    } else if value == f64::NEG_INFINITY {
        f.write_str("-Infinity")
    } else if value == 0.0 {
        f.write_str("0")
    } else {
        write!(f, "{shortest}")
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Repr::Signed(value) => write!(f, "{value}"),
            Repr::Unsigned(value) => write!(f, "{value}"),
            Repr::F32(value) => write_float(f, f64::from(value), value),
            Repr::F64(value) => write_float(f, value, value),
        }
    }
}
