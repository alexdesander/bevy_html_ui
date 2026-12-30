//! Tests of `var()` substitution.

use std::{collections::HashMap, sync::Arc};

use super::{Invalid, substitute};
use crate::limits::MAX_SUBSTITUTION_BYTES;

fn with(values: &[(&str, &str)], text: &str) -> Result<String, Invalid> {
    let values: HashMap<&str, Arc<str>> = values
        .iter()
        .map(|(name, value)| (*name, Arc::from(*value)))
        .collect();
    substitute(text, &mut |name| values.get(name).cloned()).0
}

#[test]
fn var_is_replaced_by_the_value_or_else_by_its_fallback() {
    let values = [("--a", "1px"), ("--b", "red"), ("--empty", "")];
    let cases = [
        ("var(--a)", "1px"),
        ("VAR( --a )", "1px"),
        ("calc(var(--a) + 2px)", "calc(1px + 2px)"),
        ("var(--missing, 3px)", "3px"),
        ("var(--missing,)", ""),
        ("var(--missing, var(--b))", "red"),
        ("var(--a, var(--missing))", "1px"),
        ("solid var(--b) var(--a)", "solid red 1px"),
        ("1px var(--empty) 2px", "1px  2px"),
        ("no variables", "no variables"),
        ("rgb(var(--x, 1), 2, 3)", "rgb(1, 2, 3)"),
    ];
    for (text, expected) in cases {
        assert_eq!(with(&values, text).as_deref(), Ok(expected), "{text}");
    }
}

#[test]
fn a_substituted_value_never_runs_into_its_neighbors() {
    let values = [("--n", "10"), ("--u", "px")];
    assert_eq!(with(&values, "var(--n)px").unwrap(), "10/**/px");
    assert_eq!(with(&values, "var(--n)var(--u)").unwrap(), "10/**/px");
    assert_eq!(with(&values, "var(--n)%").unwrap(), "10/**/%");
    assert_eq!(with(&values, "(var(--n))").unwrap(), "(10)");
}

#[test]
fn a_var_without_value_and_fallback_or_malformed_fails() {
    for text in [
        "var(--missing)",
        "var(a)",
        "var(--)",
        "var(--a 1px)",
        "var()",
        "calc(1px + var(--missing))",
    ] {
        assert_eq!(with(&[("--a", "1")], text), Err(Invalid::Missing), "{text}");
    }
}

#[test]
fn a_substitution_longer_than_the_limit_fails() {
    let long = "x".repeat(MAX_SUBSTITUTION_BYTES / 2 + 1);
    let values = [("--a", long.as_str())];
    assert!(with(&values, "var(--a)").is_ok());
    assert_eq!(with(&values, "var(--a) var(--a)"), Err(Invalid::TooLong));
}
