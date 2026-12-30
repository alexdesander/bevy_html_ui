//! Random documents, whose layout must be finite.

use super::*;
use crate::{html, test_support::Random};

/// A random declaration block of the properties layout reads.
fn random_declarations(random: &mut Random) -> String {
    const LENGTHS: &[&str] = &[
        "0",
        "10px",
        "-5px",
        "50%",
        "100%",
        "auto",
        "calc(10px + 20%)",
        "calc(50% - 30px)",
        "1e9px",
        "-1e9px",
        "3.3px",
    ];
    const PROPERTIES: &[(&str, &[&str])] = &[
        (
            "display",
            &[
                "block",
                "flex",
                "inline",
                "inline-block",
                "inline-flex",
                "none",
            ],
        ),
        ("position", &["static", "relative", "absolute", "fixed"]),
        ("box-sizing", &["content-box", "border-box"]),
        (
            "flex-direction",
            &["row", "row-reverse", "column", "column-reverse"],
        ),
        ("flex-wrap", &["nowrap", "wrap", "wrap-reverse"]),
        (
            "justify-content",
            &["normal", "center", "space-between", "flex-end", "stretch"],
        ),
        (
            "align-items",
            &["normal", "center", "baseline", "flex-start", "stretch"],
        ),
        ("align-self", &["auto", "end", "center"]),
        (
            "align-content",
            &["normal", "center", "space-around", "stretch"],
        ),
        ("overflow", &["visible", "hidden", "clip"]),
        ("flex-grow", &["0", "1", "1e30"]),
        ("flex-shrink", &["0", "1", "1e30"]),
        ("order", &["-1", "0", "2147483647"]),
        ("border", &["0", "3px solid", "1e9px solid"]),
    ];
    const SIZED: &[&str] = &[
        "width",
        "height",
        "min-width",
        "min-height",
        "max-width",
        "max-height",
        "margin",
        "padding",
        "top",
        "right",
        "bottom",
        "left",
        "flex-basis",
        "gap",
    ];
    let mut out = String::new();
    for _ in 0..random.below(8) {
        if random.below(2) == 0 {
            let (name, values) = PROPERTIES[random.below(PROPERTIES.len())];
            out.push_str(&format!("{name}: {}; ", random.pick(values)));
        } else {
            let name = random.pick(SIZED);
            let mut value = random.pick(LENGTHS);
            if matches!(name, "padding" | "gap" | "max-width" | "max-height") && value == "auto" {
                value = "1px";
            }
            out.push_str(&format!("{name}: {value}; "));
        }
    }
    out
}

/// A random body of up to 40 elements with random inline styles and
/// some text, `<span>`s holding text among them.
fn random_body(random: &mut Random) -> String {
    let mut out = String::new();
    let mut open = 0;
    for _ in 0..random.below(40) {
        match random.below(5) {
            0 if open > 0 => {
                out.push_str("</div>");
                open -= 1;
            }
            1 => out.push_str(random.pick(&["text", " ", "\n  "])),
            2 => out.push_str(&format!(
                "<span style=\"{}\">text</span>",
                random_declarations(random)
            )),
            _ => {
                out.push_str(&format!("<div style=\"{}\">", random_declarations(random)));
                open += 1;
            }
        }
    }
    out.push_str(&"</div>".repeat(open));
    out
}

#[test]
fn random_documents_lay_out_to_finite_rectangles_in_two_viewports() {
    // Several seeds, as rare cases such as an inline box placed
    // relatively by `right` alone come up in few documents of a seed.
    for seed in 1..=4 {
        let mut random = Random::new(seed);
        for _ in 0..300 {
            let html_style = random_declarations(&mut random);
            let body_style = random_declarations(&mut random);
            let source = format!(
                "<!DOCTYPE html>\n<html style=\"{html_style}\"><head></head><body style=\"{body_style}\">{}</body></html>",
                random_body(&mut random)
            );
            let mut document = Document::new(html::parse(&source).unwrap().dom);
            for viewport in [
                VIEWPORT,
                Viewport {
                    width: 37.5,
                    height: 0.0,
                    scale: 2.0,
                },
            ] {
                document.set_viewport(viewport);
                document.lay_out();
                assert_finite(&document, &source);
            }
        }
    }
}
