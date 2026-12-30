//! Formatters: the functions that `value | name(arguments)` calls.

use std::{borrow::Cow, collections::HashMap, fmt};

use bevy_reflect::ReflectRef;

use super::{EvalError, EvalErrorKind, Number, Value};
use crate::limits::MAX_BOUND_TEXT_BYTES;

type GameFormatter = Box<dyn Fn(&[Value<'_>]) -> Result<Value<'static>, String> + Send + Sync>;

/// The formatters that expressions call by name: the built-in ones, and the
/// ones the game registers.
///
/// The built-in ones, after the piped value:
///
/// | Formatter | Gives |
/// | --- | --- |
/// | `format(n)` | a number with `n` decimals (0 to 20), as Rust's `{:.n$}` |
/// | `round` | the nearest integer, halves away from zero (Rust's `f64::round`) |
/// | `floor`, `ceil`, `abs` | as Rust's `f64` methods of these names |
/// | `min(x)`, `max(x)` | the smaller or larger of the number and `x` |
/// | `clamp(lo, hi)` | the number, at least `lo` and then at most `hi` |
/// | `upper`, `lower` | a string in upper or lower case |
/// | `len` | the items of a list, an array or a map, the characters of a string |
pub struct Formatters {
    game: HashMap<String, GameFormatter>,
}

impl fmt::Debug for Formatters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.game.keys()).finish()
    }
}

impl Default for Formatters {
    fn default() -> Formatters {
        Formatters::new()
    }
}

impl Formatters {
    /// The built-in formatters alone.
    pub fn new() -> Formatters {
        Formatters {
            game: HashMap::new(),
        }
    }

    /// Registers a formatter by name, in place of one of that name. It gets
    /// the piped value and then the arguments in parentheses, and returns a
    /// value or an error message. A panic in it is not caught.
    pub fn insert(
        &mut self,
        name: &str,
        formatter: impl Fn(&[Value<'_>]) -> Result<Value<'static>, String> + Send + Sync + 'static,
    ) {
        self.game.insert(name.to_owned(), Box::new(formatter));
    }

    /// Calls the formatter `name`. The first of `arguments` is the piped
    /// value, and the arguments in parentheses follow.
    pub(super) fn call(
        &self,
        name: &str,
        arguments: &[Value<'_>],
    ) -> Result<Value<'static>, EvalError> {
        match self.game.get(name) {
            Some(formatter) => formatter(arguments)
                .map_err(|message| formatter_error(format!("`{name}`: {message}"))),
            None => call_built_in(name, arguments),
        }
    }
}

fn formatter_error(message: String) -> EvalError {
    EvalError::new(EvalErrorKind::Formatter, message)
}

/// How many arguments a built-in formatter takes in parentheses. `None` if
/// there is none of this name.
fn parameters(name: &str) -> Option<usize> {
    Some(match name {
        "round" | "floor" | "ceil" | "abs" | "upper" | "lower" | "len" => 0,
        "format" | "min" | "max" => 1,
        "clamp" => 2,
        _ => return None,
    })
}

fn call_built_in(name: &str, arguments: &[Value<'_>]) -> Result<Value<'static>, EvalError> {
    let Some(parameters) = parameters(name) else {
        return Err(formatter_error(format!("there is no formatter `{name}`")));
    };
    let given = arguments.len() - 1;
    if given != parameters {
        return Err(formatter_error(format!(
            "`{name}` takes {parameters} arguments in parentheses, not {given}"
        )));
    }
    let number = |index: usize| match &arguments[index] {
        Value::Number(number) => Ok(number.value()),
        other => Err(EvalError::wrong_type(format!(
            "`{name}` takes a number, not {}",
            other.describe()
        ))),
    };
    let result = match name {
        "format" => return Ok(with_decimals(number(0)?, number(1)?)),
        "upper" => return change_case(name, &arguments[0], str::to_uppercase),
        "lower" => return change_case(name, &arguments[0], str::to_lowercase),
        "len" => return length(&arguments[0]),
        "round" => number(0)?.round(),
        "floor" => number(0)?.floor(),
        "ceil" => number(0)?.ceil(),
        "abs" => number(0)?.abs(),
        "min" => number(0)?.min(number(1)?),
        "max" => number(0)?.max(number(1)?),
        // `clamp`. Not `f64::clamp`, which panics if the bounds are swapped.
        _ => number(0)?.max(number(1)?).min(number(2)?),
    };
    Ok(Value::Number(Number::from_f64(result)))
}

/// `value` with a fixed number of decimals.
fn with_decimals(value: f64, decimals: f64) -> Value<'static> {
    let decimals = decimals.clamp(0.0, 20.0) as usize;
    let text = if value.is_finite() {
        format!("{value:.decimals$}")
    } else {
        Number::from_f64(value).to_string()
    };
    Value::String(Cow::Owned(text))
}

fn change_case(
    name: &str,
    value: &Value<'_>,
    change: fn(&str) -> String,
) -> Result<Value<'static>, EvalError> {
    let Value::String(string) = value else {
        return Err(EvalError::wrong_type(format!(
            "`{name}` takes a string, not {}",
            value.describe()
        )));
    };
    let changed = change(string);
    // The other case can take more bytes.
    if changed.len() > MAX_BOUND_TEXT_BYTES {
        return Err(EvalError::too_long());
    }
    Ok(Value::String(Cow::Owned(changed)))
}

/// How many characters a string has, or how many items a list, an array or a
/// map.
fn length(value: &Value<'_>) -> Result<Value<'static>, EvalError> {
    let length = match value {
        Value::String(string) => Some(string.chars().count()),
        Value::Data(data) => match data.reflect_ref() {
            ReflectRef::List(list) => Some(list.len()),
            ReflectRef::Array(array) => Some(array.len()),
            ReflectRef::Map(map) => Some(map.len()),
            _ => None,
        },
        _ => None,
    };
    match length {
        Some(length) => Ok(Value::Number(Number::from_u128(length as u128))),
        None => Err(EvalError::wrong_type(format!(
            "`len` takes a list, a map or a string, not {}",
            value.describe()
        ))),
    }
}
