//! Tests of whole sheets, and the helpers that they share.

mod font_face;
mod imports;
mod keyframes;
mod rules;

use super::{parse::IMPORT_TOO_LATE, *};

fn parse(source: &str) -> (Vec<Rule>, Vec<Diagnostic>) {
    let (sheet, diagnostics) = Stylesheet::parse(source, Location::START);
    (sheet.rules, diagnostics)
}

/// Each rule as a short line: style rules by their first declaration's
/// property, others by kind, nested rules in brackets.
fn outline(rules: &[Rule]) -> Vec<String> {
    rules
        .iter()
        .map(|rule| match rule {
            Rule::Style(style) => style
                .declarations
                .declarations
                .first()
                .map_or("{}".to_owned(), |declaration| {
                    declaration.property.name().to_owned()
                }),
            Rule::Media(media) => format!("@media [{}]", outline(&media.rules).join(", ")),
            Rule::Import(import) => format!("@import {}", import.url),
            Rule::FontFace(face) => format!("@font-face {}", face.family),
            Rule::Keyframes(keyframes) => format!("@keyframes {}", keyframes.name),
            Rule::StartingStyle(rules) => {
                format!("@starting-style [{}]", outline(rules).join(", "))
            }
        })
        .collect()
}

fn messages(diagnostics: &[Diagnostic]) -> Vec<&str> {
    diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.as_str())
        .collect()
}
