//! How numbers in messages show: with the digits and separators of the
//! language, and with the options of the function `NUMBER`.

use std::cell::Cell;

use icu_decimal::{DecimalFormatter, options::GroupingStrategy};
use icu_locale::Locale;
use intl_memoizer::{Memoizable, concurrent::IntlLangMemoizer};
use unic_langid::LanguageIdentifier;

use crate::fluent_bundle::{FluentArgs, FluentValue};

/// A number formatter, which Fluent keeps per language and grouping.
struct Formatter(DecimalFormatter);

impl Memoizable for Formatter {
    type Args = bool;
    type Error = icu_provider::DataError;

    fn construct(lang: LanguageIdentifier, grouping: bool) -> Result<Self, Self::Error> {
        let locale: Locale = lang.to_string().parse().expect("validated language");
        let strategy = if grouping {
            GroupingStrategy::Auto
        } else {
            GroupingStrategy::Never
        };
        DecimalFormatter::try_new(locale.into(), strategy.into()).map(Self)
    }
}

/// The text of `value`, or `None` if it is no number. Fluent calls this for
/// every value in a message.
pub(super) fn format(value: &FluentValue, memoizer: &IntlLangMemoizer) -> Option<String> {
    let FluentValue::Number(n) = value else {
        return None;
    };
    let Some(mut decimal) = n.displayed() else {
        return Some(
            if n.value.is_nan() {
                "NaN"
            } else if n.value.is_sign_negative() {
                "-∞"
            } else {
                "∞"
            }
            .into(),
        );
    };
    if let Some(min) = n.options.minimum_integer_digits {
        decimal.pad_start(min as i16);
    }
    Some(
        memoizer
            .with_try_get::<Formatter, _, _>(n.options.use_grouping, |formatter| {
                formatter.0.format(&decimal).to_string()
            })
            .expect("compiled decimal data includes the root locale"),
    )
}

thread_local! {
    /// The problem of the last calls of `NUMBER`. A function of Fluent has no
    /// other way to report one, and does not know the message it is in.
    static PROBLEM: Cell<Option<Problem>> = const { Cell::new(None) };
}

/// What is wrong with a call of `NUMBER`.
pub(super) enum Problem {
    /// The option with this name is unknown or has an invalid value. It is
    /// ignored.
    Option(String),
    /// The call has no number, or more than one.
    Operand,
}

/// Takes the problem noted since the last call, if there is one.
pub(super) fn take_problem() -> Option<Problem> {
    PROBLEM.take()
}

/// Notes that the option `name` is ignored. The first problem is kept.
fn note_ignored_option(name: &str) {
    PROBLEM.set(
        PROBLEM
            .take()
            .or_else(|| Some(Problem::Option(name.into()))),
    );
}

/// The function `NUMBER`: its only argument with the `named` options.
pub(super) fn number<'a>(args: &[FluentValue<'a>], named: &FluentArgs) -> FluentValue<'a> {
    let [FluentValue::Number(value)] = args else {
        PROBLEM.set(Some(Problem::Operand));
        return FluentValue::Error;
    };
    let mut n = value.clone();
    let options = &mut n.options;
    // A decimal literal carries its own minimum, which a smaller maximum overrides.
    let mut explicit_min = false;
    for (name, value) in named.iter() {
        match (name, value) {
            ("useGrouping", FluentValue::String(s)) if s == "true" || s == "false" => {
                options.use_grouping = s == "true";
            }
            (_, FluentValue::Number(d))
                if (0.0..=20.0).contains(&d.value) && d.value.fract() == 0.0 =>
            {
                let digits = Some(d.value as usize);
                match name {
                    "minimumFractionDigits" => {
                        options.minimum_fraction_digits = digits;
                        explicit_min = true;
                    }
                    "maximumFractionDigits" => options.maximum_fraction_digits = digits,
                    "minimumIntegerDigits" => options.minimum_integer_digits = digits,
                    _ => note_ignored_option(name),
                }
            }
            _ => note_ignored_option(name),
        }
    }
    if let (Some(min), Some(max)) = (
        options.minimum_fraction_digits,
        options.maximum_fraction_digits,
    ) && min > max
    {
        if explicit_min {
            note_ignored_option("minimumFractionDigits");
        }
        options.minimum_fraction_digits = None;
    }
    n.into()
}
