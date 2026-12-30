use cssparser::color::all_named_colors;

use crate::css::{PropertyId, parse_value};

fn color(input: &str) -> Option<String> {
    parse_value(&PropertyId::Color, input)
        .ok()
        .map(|value| value.to_css())
}

#[test]
fn every_named_color_has_its_value() {
    let mut count = 0;
    for (name, (r, g, b)) in all_named_colors() {
        assert_eq!(color(name), Some(format!("rgb({r}, {g}, {b})")), "{name}");
        assert_eq!(color(&name.to_uppercase()), color(name), "{name}");
        count += 1;
    }
    assert!(count >= 148, "{count}");
    assert_eq!(color("rebeccapurple").as_deref(), Some("rgb(102, 51, 153)"));
}

/// Each value as Chromium 158 serializes it from `getComputedStyle`
/// (checked on 2026-11-21).
#[test]
fn color_syntaxes_give_the_values_chromium_computes() {
    let cases = [
        ("#abc", "rgb(170, 187, 204)"),
        ("#abcd", "rgba(170, 187, 204, 0.867)"),
        ("#aabbcc", "rgb(170, 187, 204)"),
        ("#AABBCCDD", "rgba(170, 187, 204, 0.867)"),
        ("#12345678", "rgba(18, 52, 86, 0.47)"),
        ("rgb(10%, 20%, 30%)", "rgb(26, 51, 77)"),
        ("rgba(10%, 20%, 30%, 40%)", "rgba(26, 51, 77, 0.4)"),
        ("rgb(10 20% 30)", "rgb(10, 51, 30)"),
        ("rgba(1 2 3 / 0.2)", "rgba(1, 2, 3, 0.2)"),
        ("rgb(1, 2, 3, 0.25)", "rgba(1, 2, 3, 0.25)"),
        ("rgb(1 2 3 / -1)", "rgba(1, 2, 3, 0)"),
        ("rgb(1 2 3 / 1e30)", "rgb(1, 2, 3)"),
        ("rgba(1,2,3,0.123456)", "rgba(1, 2, 3, 0.12)"),
        ("rgba(1,2,3,0.123)", "rgba(1, 2, 3, 0.12)"),
        ("rgba(1,2,3,0.1245)", "rgba(1, 2, 3, 0.125)"),
        ("rgba(1,2,3,0.3)", "rgba(1, 2, 3, 0.3)"),
        ("rgba(1,2,3,0.5)", "rgba(1, 2, 3, 0.5)"),
        ("rgba(1,2,3,0.6666667)", "rgba(1, 2, 3, 0.667)"),
        ("rgba(1,2,3,0.005)", "rgba(1, 2, 3, 0.004)"),
        ("rgba(1,2,3,0.001)", "rgba(1, 2, 3, 0)"),
        ("rgba(1,2,3,0.996)", "rgba(1, 2, 3, 0.996)"),
        ("rgba(1,2,3,0.999)", "rgb(1, 2, 3)"),
        ("rgba(1,2,3,0)", "rgba(1, 2, 3, 0)"),
        ("rgb(300,-2,3)", "rgb(255, 0, 3)"),
        ("rgb(1.4 2.6 3 / 50%)", "rgba(1, 3, 3, 0.5)"),
        ("rgb(127.5 0 0)", "rgb(128, 0, 0)"),
        ("RGB(1,2,3)", "rgb(1, 2, 3)"),
        ("rgba(1,2,3)", "rgb(1, 2, 3)"),
        ("hsl(0, 100%, 50%)", "rgb(255, 0, 0)"),
        ("hsla(240, 100%, 50%, 0.5)", "rgba(0, 0, 255, 0.5)"),
        ("hsl(120deg 50% 25%)", "rgb(32, 96, 32)"),
        ("hsl(0.5turn 100% 50%)", "rgb(0, 255, 255)"),
        ("hsl(3.14159rad 100% 50%)", "rgb(0, 255, 255)"),
        ("hsl(200grad 100% 50%)", "rgb(0, 255, 255)"),
        ("hsl(30 60 70)", "rgb(224, 179, 133)"),
        ("hsl(-120 100% 50%)", "rgb(0, 0, 255)"),
        ("hsl(210 40% 60% / 70%)", "rgba(112, 153, 194, 0.7)"),
        ("hsl(45 80% 33%)", "rgb(151, 118, 17)"),
        ("hsl(300 100% 25%)", "rgb(128, 0, 128)"),
        ("hsl(120 100% 50% / 0.3)", "rgba(0, 255, 0, 0.3)"),
        ("transparent", "rgba(0, 0, 0, 0)"),
        ("currentcolor", "currentcolor"),
        ("CurrentColor", "currentcolor"),
    ];
    for (input, expected) in cases {
        assert_eq!(color(input).as_deref(), Some(expected), "{input}");
    }
}

#[test]
fn malformed_colors_are_rejected() {
    let cases = [
        "#12",
        "#12345",
        "#1234567",
        "#xyz",
        "rgb(10, 20%, 30)",
        "rgb(1, 2)",
        "rgb(1 2 3 4)",
        "rgb(1, 2, 3 / 0.5)",
        "rgb(none, 1, 2)",
        "rgb(1 2 3 /)",
        "hsl(90, 30, 40)",
        "hsl(90deg, 30%)",
        "hsl(1px 30% 40%)",
        "rgb()",
        "notacolor",
        "\"red\"",
    ];
    for input in cases {
        assert_eq!(color(input), None, "{input}");
    }
}

#[test]
fn none_in_the_modern_syntax_counts_as_zero() {
    // Chromium keeps the `none` and writes the color as `color(srgb ...)`. The
    // channel is 0 in both forms.
    assert_eq!(color("rgb(none 10 20)").as_deref(), Some("rgb(0, 10, 20)"));
    assert_eq!(
        color("hsl(none 0% 50%)").as_deref(),
        Some("rgb(128, 128, 128)")
    );
}
