use std::borrow::Cow;
use std::default::Default;
use std::str::FromStr;

use icu_decimal::input::{Decimal, FloatPrecision};
use intl_pluralrules::operands::PluralOperands;

use crate::fluent_bundle::types::FluentValue;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct FluentNumberOptions {
    pub use_grouping: bool,
    pub minimum_integer_digits: Option<usize>,
    pub minimum_fraction_digits: Option<usize>,
    pub maximum_fraction_digits: Option<usize>,
}

impl Default for FluentNumberOptions {
    fn default() -> Self {
        Self {
            use_grouping: true,
            minimum_integer_digits: None,
            minimum_fraction_digits: None,
            maximum_fraction_digits: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FluentNumber {
    pub value: f64,
    pub options: FluentNumberOptions,
}

impl FluentNumber {
    pub const fn new(value: f64, options: FluentNumberOptions) -> Self {
        Self { value, options }
    }

    pub fn as_string(&self) -> Cow<'static, str> {
        let mut val = self.value.to_string();
        if let Some(minfd) = self.options.minimum_fraction_digits {
            if let Some(pos) = val.find('.') {
                let frac_num = val.len() - pos - 1;
                let missing = minfd.saturating_sub(frac_num);
                val = format!("{}{}", val, "0".repeat(missing));
            } else {
                val = format!("{}.{}", val, "0".repeat(minfd));
            }
        }
        val.into()
    }
}

impl FromStr for FluentNumber {
    type Err = std::num::ParseFloatError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        f64::from_str(input).map(|n| {
            let mfd = input.find('.').map(|pos| input.len() - pos - 1);
            let opts = FluentNumberOptions {
                minimum_fraction_digits: mfd,
                ..Default::default()
            };
            Self::new(n, opts)
        })
    }
}

impl From<FluentNumber> for FluentValue<'_> {
    fn from(input: FluentNumber) -> Self {
        FluentValue::Number(input)
    }
}

macro_rules! from_num {
    ($num:ty) => {
        impl From<$num> for FluentNumber {
            fn from(n: $num) -> Self {
                Self {
                    value: n as f64,
                    options: FluentNumberOptions::default(),
                }
            }
        }
        impl From<&$num> for FluentNumber {
            fn from(n: &$num) -> Self {
                Self {
                    value: *n as f64,
                    options: FluentNumberOptions::default(),
                }
            }
        }
        impl From<$num> for FluentValue<'_> {
            fn from(n: $num) -> Self {
                FluentValue::Number(n.into())
            }
        }
        impl From<&$num> for FluentValue<'_> {
            fn from(n: &$num) -> Self {
                FluentValue::Number(n.into())
            }
        }
    };
    ($($num:ty)+) => {
        $(from_num!($num);)+
    };
}

impl FluentNumber {
    /// The decimal shared by the formatter and selectors, or None for nonfinite values.
    pub fn displayed(&self) -> Option<Decimal> {
        let min = self.options.minimum_fraction_digits.unwrap_or(0).min(20);
        let max = self
            .options
            .maximum_fraction_digits
            .unwrap_or(3.max(min))
            .min(20);
        let mut decimal =
            Decimal::try_from_f64(self.value, FloatPrecision::Magnitude(-(max as i16))).ok()?;
        decimal.trim_end();
        decimal.pad_end(-(min as i16));
        Some(decimal)
    }

    pub(super) fn displayed_value(&self) -> f64 {
        self.displayed()
            .map(|d| d.to_string().parse().unwrap())
            .unwrap_or(self.value)
    }
}

impl From<&FluentNumber> for PluralOperands {
    fn from(input: &FluentNumber) -> Self {
        // For oversized operands preserve the suffix used by CLDR modulo rules.
        fn digits(s: &str) -> u64 {
            if s.is_empty() {
                return 0;
            }
            s.parse().unwrap_or_else(|_| {
                1_000_000_000_000_000_000 + s[s.len() - 18..].parse::<u64>().unwrap()
            })
        }

        let Some(decimal) = input.displayed() else {
            return Self {
                n: input.value.abs(),
                ..Self::from(0u64)
            };
        };
        let text = decimal.absolute.to_string();
        let (integer, fraction) = text.split_once('.').unwrap_or((&text, ""));
        let trimmed = fraction.trim_end_matches('0');
        Self {
            n: text.parse().unwrap(),
            i: digits(integer),
            v: fraction.len(),
            w: trimmed.len(),
            f: digits(fraction),
            t: digits(trimmed),
        }
    }
}

from_num!(i8 i16 i32 i64 i128 isize);
from_num!(u8 u16 u32 u64 u128 usize);
from_num!(f32 f64);

#[cfg(test)]
mod tests {
    use crate::fluent_bundle::types::FluentValue;

    #[test]
    fn value_from_copy_ref() {
        let x = 1i16;
        let y = &x;
        let z: FluentValue = y.into();
        assert_eq!(z, FluentValue::try_number("1"));
    }
}
