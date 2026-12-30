use crate::{
    css::{PropertyId, parse_value},
    limits::MAX_CALC_DEPTH,
};

fn flex_basis(input: &str) -> Option<String> {
    parse_value(&PropertyId::FlexBasis, input)
        .ok()
        .map(|value| value.to_css())
}

/// Each value as Chromium 158 serializes the computed `flex-basis`, where
/// it keeps `calc()` (checked on 2026-11-21), except where noted.
#[test]
fn calc_simplifies_sums_products_and_nesting() {
    let cases = [
        ("calc(10px + 50%)", "calc(50% + 10px)"),
        ("calc(2 * (10px + 5%))", "calc(10% + 20px)"),
        ("calc((100% - 20px) / 3)", "calc(33.3333% - 6.66667px)"),
        ("calc(1px - 50%)", "calc(-50% + 1px)"),
        ("calc(50% + 1px - 1px)", "50%"),
        ("calc(10px*2/4)", "5px"),
        ("calc(1px * 2 * 3 / 4)", "1.5px"),
        ("calc(pi * 1px)", "3.14159px"),
        ("calc(e * 1px)", "2.71828px"),
        // Chromium resolves units other than percentages when computing.
        ("calc(calc(1em + 2px) * 2 - 1rem)", "calc(2em + 4px - 1rem)"),
        (
            "calc(10vw + 10vh + 1vmin + 1vmax + 1px + 1em + 1rem + 1%)",
            "calc(1% + 1em + 1px + 1rem + 10vh + 1vmax + 1vmin + 10vw)",
        ),
        ("CALC( (((1px))) )", "1px"),
        ("calc(-5px)", "0px"),
        ("calc(10px - 10px)", "0px"),
        ("calc(100% / 4)", "25%"),
    ];
    for (input, expected) in cases {
        assert_eq!(flex_basis(input).as_deref(), Some(expected), "{input}");
    }
}

#[test]
fn calc_rejects_mismatched_types_and_missing_whitespace() {
    let cases = [
        "calc(1px +2px)",
        "calc(1px+ 2px)",
        "calc(1px * 2px)",
        "calc(2 / 1px)",
        "calc(1px + 2)",
        "calc(5)",
        "calc(0 + 5px)",
        "calc()",
        "calc(1px 2px)",
        "calc(foo)",
        "calc(1pt)",
    ];
    for input in cases {
        assert_eq!(flex_basis(input), None, "{input}");
    }
    assert_eq!(
        parse_value(&PropertyId::BorderTopWidth, "calc(1px + 1%)").ok(),
        None
    );
}

#[test]
fn values_that_are_not_finite_become_the_largest_finite_value_or_zero() {
    let cases = [
        ("calc(1px / 0)", "3.40282e+38px"),
        ("calc(-1px / 0)", "0px"),
        ("calc(infinity * 1px)", "3.40282e+38px"),
        ("calc(NaN * 1px)", "0px"),
        ("calc(10px * 1e38 * 10)", "3.40282e+38px"),
        ("calc(1e999px)", "3.40282e+38px"),
        ("calc(infinity * 1px - infinity * 1px)", "0px"),
        ("1e999px", "3.40282e+38px"),
    ];
    for (input, expected) in cases {
        assert_eq!(flex_basis(input).as_deref(), Some(expected), "{input}");
    }
    let margin = parse_value(&PropertyId::MarginLeft, "calc(-1px / 0)").unwrap();
    assert_eq!(margin.to_css(), "-3.40282e+38px");
}

#[test]
fn calc_nests_up_to_its_depth_limit() {
    let nested = |depth: usize| {
        let inner = "calc(".repeat(depth - 1);
        format!("calc({inner}1px{}", ")".repeat(depth))
    };
    for depth in 1..=MAX_CALC_DEPTH {
        assert_eq!(
            flex_basis(&nested(depth)).as_deref(),
            Some("1px"),
            "{depth}"
        );
    }
    assert_eq!(flex_basis(&nested(MAX_CALC_DEPTH + 1)), None);
    assert_eq!(flex_basis(&nested(10_000)), None);
}
