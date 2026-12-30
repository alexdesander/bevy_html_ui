use super::*;
use crate::{
    Location,
    css::{Declared, parse_declarations, parse_shorthand},
};

/// The longhands a declaration expands to, as `name: value` joined by
/// `; `, or the diagnostics.
fn expand(source: &str) -> String {
    let (block, diagnostics) = parse_declarations(source, Location::START);
    if !diagnostics.is_empty() {
        return format!("{diagnostics:?}");
    }
    let lines: Vec<String> = block
        .declarations
        .iter()
        .map(|declaration| match &declaration.value {
            Declared::Value(value) => {
                format!("{}: {}", declaration.property.name(), value.to_css())
            }
            other => format!("{}: {other:?}", declaration.property.name()),
        })
        .collect();
    lines.join("; ")
}

#[rustfmt::skip]
const EXPANSIONS: &[(&str, &str)] = &[
    ("margin: 1px",
        "margin-top: 1px; margin-right: 1px; margin-bottom: 1px; margin-left: 1px"),
    ("margin: 1px auto",
        "margin-top: 1px; margin-right: auto; margin-bottom: 1px; margin-left: auto"),
    ("margin: 1px 2px -3px",
        "margin-top: 1px; margin-right: 2px; margin-bottom: -3px; margin-left: 2px"),
    ("margin: 1px 2px 3px 4%",
        "margin-top: 1px; margin-right: 2px; margin-bottom: 3px; margin-left: 4%"),
    ("padding: 1px 2px",
        "padding-top: 1px; padding-right: 2px; padding-bottom: 1px; padding-left: 2px"),
    ("inset: 0 auto", "top: 0px; right: auto; bottom: 0px; left: auto"),
    ("inset: 1px 2px 3px 4px", "top: 1px; right: 2px; bottom: 3px; left: 4px"),
    ("border: 1px solid red",
        "border-top-width: 1px; border-right-width: 1px; border-bottom-width: 1px; \
         border-left-width: 1px; border-top-style: solid; border-right-style: solid; \
         border-bottom-style: solid; border-left-style: solid; \
         border-top-color: rgb(255, 0, 0); border-right-color: rgb(255, 0, 0); \
         border-bottom-color: rgb(255, 0, 0); border-left-color: rgb(255, 0, 0); border-image-source: none; border-image-slice: 100%; \
         border-image-width: 1; border-image-outset: 0; border-image-repeat: stretch"),
    ("border: solid",
        "border-top-width: 3px; border-right-width: 3px; border-bottom-width: 3px; \
         border-left-width: 3px; border-top-style: solid; border-right-style: solid; \
         border-bottom-style: solid; border-left-style: solid; \
         border-top-color: currentcolor; border-right-color: currentcolor; \
         border-bottom-color: currentcolor; border-left-color: currentcolor; border-image-source: none; border-image-slice: 100%; \
         border-image-width: 1; border-image-outset: 0; border-image-repeat: stretch"),
    ("border-top: blue thin",
        "border-top-width: 1px; border-top-style: none; border-top-color: rgb(0, 0, 255)"),
    ("border-right: 2px",
        "border-right-width: 2px; border-right-style: none; \
         border-right-color: currentcolor"),
    ("border-bottom: none",
        "border-bottom-width: 3px; border-bottom-style: none; \
         border-bottom-color: currentcolor"),
    ("border-left: solid 0 transparent",
        "border-left-width: 0px; border-left-style: solid; \
         border-left-color: rgba(0, 0, 0, 0)"),
    ("border-width: thin thick",
        "border-top-width: 1px; border-right-width: 5px; border-bottom-width: 1px; \
         border-left-width: 5px"),
    ("border-style: solid none none",
        "border-top-style: solid; border-right-style: none; border-bottom-style: none; \
         border-left-style: none"),
    ("border-color: red green blue black",
        "border-top-color: rgb(255, 0, 0); border-right-color: rgb(0, 128, 0); \
         border-bottom-color: rgb(0, 0, 255); border-left-color: rgb(0, 0, 0)"),
    ("border-radius: 5px",
        "border-top-left-radius: 5px; border-top-right-radius: 5px; \
         border-bottom-right-radius: 5px; border-bottom-left-radius: 5px"),
    ("border-radius: 1px 2px 3px",
        "border-top-left-radius: 1px; border-top-right-radius: 2px; \
         border-bottom-right-radius: 3px; border-bottom-left-radius: 2px"),
    ("border-radius: 1px 2px / 10% 20% 30% 40%",
        "border-top-left-radius: 1px 10%; border-top-right-radius: 2px 20%; \
         border-bottom-right-radius: 1px 30%; border-bottom-left-radius: 2px 40%"),
    ("flex: 1", "flex-grow: 1; flex-shrink: 1; flex-basis: 0%"),
    ("flex: 2 3", "flex-grow: 2; flex-shrink: 3; flex-basis: 0%"),
    ("flex: 1 1 0", "flex-grow: 1; flex-shrink: 1; flex-basis: 0px"),
    ("flex: 10px", "flex-grow: 1; flex-shrink: 1; flex-basis: 10px"),
    ("flex: 30% 2", "flex-grow: 2; flex-shrink: 1; flex-basis: 30%"),
    ("flex: auto", "flex-grow: 1; flex-shrink: 1; flex-basis: auto"),
    ("flex: none", "flex-grow: 0; flex-shrink: 0; flex-basis: auto"),
    ("flex-flow: wrap", "flex-direction: row; flex-wrap: wrap"),
    ("flex-flow: wrap-reverse column", "flex-direction: column; flex-wrap: wrap-reverse"),
    ("flex-flow: row-reverse", "flex-direction: row-reverse; flex-wrap: nowrap"),
    ("gap: 10px", "row-gap: 10px; column-gap: 10px"),
    ("gap: normal 5%", "row-gap: normal; column-gap: 5%"),
    ("font: 12px serif",
        "font-style: normal; font-weight: 400; font-stretch: 100%; font-size: 12px; \
         line-height: normal; font-family: serif"),
    ("font: italic bold condensed 1.5em/2 \"My Font\", sans-serif",
        "font-style: italic; font-weight: 700; font-stretch: 75%; font-size: 1.5em; \
         line-height: 2; font-family: \"My Font\", sans-serif"),
    ("font: normal 300 large/20px Arial",
        "font-style: normal; font-weight: 300; font-stretch: 100%; font-size: large; \
         line-height: 20px; font-family: Arial"),
    ("font: bolder 12px serif",
        "font-style: normal; font-weight: bolder; font-stretch: 100%; font-size: 12px; \
         line-height: normal; font-family: serif"),
    ("font: normal normal normal normal 0 a",
        "font-style: normal; font-weight: 400; font-stretch: 100%; font-size: 0px; \
         line-height: normal; font-family: a"),
    ("overflow: hidden", "overflow-x: hidden; overflow-y: hidden"),
    ("overflow: clip visible", "overflow-x: clip; overflow-y: visible"),
    ("overflow: auto scroll", "overflow-x: auto; overflow-y: scroll"),
    ("text-decoration: underline", "text-decoration-line: underline"),
    ("text-decoration: none", "text-decoration-line: none"),
    ("text-decoration: line-through underline",
        "text-decoration-line: underline line-through"),
    ("background-position: 5px",
        "background-position-x: 5px; background-position-y: 50%"),
    ("background-position: bottom 1px right, top, left 10px",
        "background-position-x: 100%, 50%, 0%; \
         background-position-y: calc(100% - 1px), 0%, 10px"),
    ("background: red",
        "background-color: rgb(255, 0, 0); background-image: none; \
         background-position-x: 0%; background-position-y: 0%; \
         background-size: auto; background-repeat: repeat; background-origin: padding-box; \
         background-clip: border-box"),
    ("background: none",
        "background-color: rgba(0, 0, 0, 0); background-image: none; \
         background-position-x: 0%; background-position-y: 0%; \
         background-size: auto; background-repeat: repeat; background-origin: padding-box; \
         background-clip: border-box"),
    ("background: #0000ff none",
        "background-color: rgb(0, 0, 255); background-image: none; \
         background-position-x: 0%; background-position-y: 0%; \
         background-size: auto; background-repeat: repeat; background-origin: padding-box; \
         background-clip: border-box"),
    ("background: linear-gradient(red), red",
        "background-color: rgb(255, 0, 0); \
         background-image: linear-gradient(rgb(255, 0, 0)), none; \
         background-position-x: 0%, 0%; background-position-y: 0%, 0%; \
         background-size: auto, auto; background-repeat: repeat, repeat; \
         background-origin: padding-box, padding-box; \
         background-clip: border-box, border-box"),
    ("background: content-box round space red left 5px top/cover none",
        "background-color: rgb(255, 0, 0); background-image: none; \
         background-position-x: 5px; background-position-y: 0%; background-size: cover; \
         background-repeat: round space; background-origin: content-box; \
         background-clip: content-box"),
    ("background: padding-box border-box no-repeat, 1px 2px / 3px blue",
        "background-color: rgb(0, 0, 255); background-image: none, none; \
         background-position-x: 0%, 1px; background-position-y: 0%, 2px; \
         background-size: auto, 3px auto; background-repeat: no-repeat, repeat; \
         background-origin: padding-box, padding-box; \
         background-clip: border-box, border-box"),
    ("background: url(a.png) 5px / 3px, round url(\"b c.png\") red",
        "background-color: rgb(255, 0, 0); \
         background-image: url(\"a.png\"), url(\"b c.png\"); \
         background-position-x: 5px, 0%; background-position-y: 50%, 0%; \
         background-size: 3px auto, auto; background-repeat: repeat, round; \
         background-origin: padding-box, padding-box; \
         background-clip: border-box, border-box"),
    ("border-image: round fill 5 10% / 1 2px auto / 3 url(a.png)",
        "border-image-source: url(\"a.png\"); border-image-slice: 5 10% fill; \
         border-image-width: 1 2px auto; border-image-outset: 3; border-image-repeat: round"),
    ("border-image: 5 / / 2px 1 2px 0",
        "border-image-source: none; border-image-slice: 5; border-image-width: 1; \
         border-image-outset: 2px 1 2px 0; border-image-repeat: stretch"),
    // Recorded from Chromium 158 in `cascade/transition-shorthand` and
    // `cascade/animation-shorthand`.
    ("transition: ease-in 1s opacity 2s",
        "transition-property: opacity; transition-duration: 1s; \
         transition-timing-function: ease-in; transition-delay: 2s; transition-behavior: normal"),
    ("transition: -1s ease ease, 1s -1s allow-discrete normal",
        "transition-property: ease, normal; transition-duration: 0s, 1s; \
         transition-timing-function: ease, ease; transition-delay: -1s, -1s; \
         transition-behavior: normal, allow-discrete"),
    ("transition: none 1s",
        "transition-property: none; transition-duration: 1s; transition-timing-function: ease; \
         transition-delay: 0s; transition-behavior: normal"),
    ("animation: paused both alternate infinite 2s ease-in 1s spin",
        "animation-name: spin; animation-duration: 2s; animation-timing-function: ease-in; \
         animation-delay: 1s; animation-iteration-count: infinite; animation-direction: alternate; \
         animation-fill-mode: both; animation-play-state: paused"),
    ("animation: ease ease, none none, infinite 1s infinite, auto -1s 2 reverse",
        "animation-name: ease, none, infinite, none; animation-duration: 0s, 0s, 1s, 0s; \
         animation-timing-function: ease, ease, ease, ease; animation-delay: 0s, 0s, 0s, -1s; \
         animation-iteration-count: 1, 1, infinite, 2; \
         animation-direction: normal, normal, normal, reverse; \
         animation-fill-mode: none, none, none, none; \
         animation-play-state: running, running, running, running"),
    ("margin: inherit",
        "margin-top: Keyword(Inherit); margin-right: Keyword(Inherit); \
         margin-bottom: Keyword(Inherit); margin-left: Keyword(Inherit)"),
];

#[test]
fn shorthands_expand_to_every_longhand_with_omitted_parts_at_their_defaults() {
    for (source, expected) in EXPANSIONS {
        assert_eq!(expand(source), *expected, "{source}");
    }
}

#[test]
fn every_shorthand_is_tested() {
    for shorthand in Shorthand::ALL {
        let prefix = format!("{}:", shorthand.name());
        assert!(
            EXPANSIONS
                .iter()
                .any(|(source, _)| source.starts_with(&prefix)),
            "{}",
            shorthand.name()
        );
    }
}

#[test]
fn invalid_shorthand_values_are_dropped() {
    let invalid = [
        "margin: 1px 2px 3px 4px 5px",
        "margin: red",
        "padding: -1px",
        "inset: none",
        "border: 1px 2px",
        "border: solid solid",
        "border-top: red blue",
        "border-width: 10%",
        "border-radius: 1px /",
        "border-radius: / 1px",
        "border-radius: 1px / 2px / 3px",
        "flex: 1 2 3",
        "flex: auto auto",
        "flex: -1",
        "flex-flow: row column",
        "gap: 1px 2px 3px",
        "font: bold",
        "font: 12px",
        "font: serif 12px",
        "font: italic italic 12px a",
        "font: 12px/ serif",
        "overflow: hidden visible clip",
        "text-decoration: underline underline",
        "background: red blue",
        "background: none none",
        "background: red, none",
        "background: none,",
        "background: / 10px",
        "background: 10px 20px red / 5px",
        "background: left / cover / cover",
        "background: cover",
        "background: left 1px 2px",
        "background: center 10px left",
        "background: no-repeat 10px no-repeat",
        "background: padding-box content-box border-box",
        "border-image: fill",
        "border-image: 5 /",
        "border-image: 5 / 1px /",
        "border-image: 5 5 5 5 5",
        "border-image: url(a.png) none",
        "border-image: / 1px",
        "border-image: 5 url(a.png) / 1px",
        "border-image: round round round",
        "border-image: no-repeat",
        "background-position: 10px left",
        "background-position: left left",
        "background-position: left 10px 5px",
        "background-position: center 10px left",
        "background-position: 1px 2px 3px",
        // Recorded from Chromium 158 as dropped.
        "transition: none, opacity 1s",
        "transition: 1s 2s 3s",
        "transition: opacity color",
        "transition: opacity 1s,",
        "transition: opacity 1s initial",
        "animation: normal normal normal",
        "animation: spin fade",
        "animation: spin, ",
        "animation: default",
        "animation: 1s 2s 3s",
        "animation: inherit 1s",
    ];
    for source in invalid {
        let (block, diagnostics) = parse_declarations(source, Location::START);
        assert!(block.declarations.is_empty(), "{source}: {block:?}");
        assert!(
            diagnostics[0].message.contains("invalid value"),
            "{source}: {diagnostics:?}"
        );
    }
}

#[test]
fn shorthand_parts_the_crate_lacks_are_reported_as_not_supported() {
    let unsupported = [
        ("background: red src(\"a.png\")", "`src()`"),
        (
            "background: conic-gradient(red, blue)",
            "`conic-gradient()`",
        ),
        ("background: red fixed", "`fixed`"),
        ("background: scroll", "`scroll`"),
        ("background: none, local red", "`local`"),
        ("background: text red", "`text`"),
        ("background: border-area", "`border-area`"),
        ("background: red 10pt 20px", "the unit `pt`"),
        ("border: 1px dotted red", "`dotted`"),
        (
            "border-image: conic-gradient(red, blue) 5",
            "`conic-gradient()`",
        ),
        ("border-image: calc(1 + 2)", "`calc()` on numbers"),
        ("font: small-caps 12px serif", "`small-caps`"),
        ("font: caption", "`caption`"),
        ("font: oblique 10deg 12px serif", "an angle"),
        (
            "text-decoration: underline red",
            "a style, color or thickness",
        ),
        (
            "text-decoration: wavy underline",
            "a style, color or thickness",
        ),
        ("text-decoration: overline", "`overline`"),
        ("overflow: overlay", "`overlay`"),
        ("margin: 1px 2pt", "the unit `pt`"),
        ("flex: content", "`content`"),
    ];
    for (source, what) in unsupported {
        let (block, diagnostics) = parse_declarations(source, Location::START);
        assert!(block.declarations.is_empty(), "{source}");
        let message = &diagnostics[0].message;
        assert!(
            message.contains(what) && message.contains("not supported"),
            "{source}: {message}"
        );
    }
}

/// Chromium 158 accepts each of these (checked on 2026-11-21).
#[test]
fn a_calc_size_in_flex_and_font_is_not_taken_for_a_number() {
    let cases = [
        (
            "flex: calc(10px + 5%)",
            "flex-grow: 1; flex-shrink: 1; flex-basis: calc(5% + 10px)",
        ),
        (
            "flex: 1 calc(50% - 10px)",
            "flex-grow: 1; flex-shrink: 1; flex-basis: calc(50% - 10px)",
        ),
        (
            "font: calc(12px + 1em) serif",
            "font-style: normal; font-weight: 400; font-stretch: 100%; \
             font-size: calc(1em + 12px); line-height: normal; font-family: serif",
        ),
        (
            "font: italic calc(12px) serif",
            "font-style: italic; font-weight: 400; font-stretch: 100%; font-size: 12px; \
             line-height: normal; font-family: serif",
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(expand(source), expected, "{source}");
    }
}

/// Chromium 158 gives the same longhands (checked on 2026-11-21).
#[test]
fn a_calc_size_in_flex_and_font_is_found_in_any_position() {
    let font = |size: &str, line_height: &str| {
        format!(
            "font-style: normal; font-weight: 400; font-stretch: 100%; font-size: {size}; \
             line-height: {line_height}; font-family: serif"
        )
    };
    let cases = [
        (
            "flex: calc(10px) 2 3",
            "flex-grow: 2; flex-shrink: 3; flex-basis: 10px".to_owned(),
        ),
        (
            "flex: 2 calc(10px)",
            "flex-grow: 2; flex-shrink: 1; flex-basis: 10px".to_owned(),
        ),
        (
            "flex: 2 3 calc(10% + 1px)",
            "flex-grow: 2; flex-shrink: 3; flex-basis: calc(10% + 1px)".to_owned(),
        ),
        (
            "flex: calc(10%)",
            "flex-grow: 1; flex-shrink: 1; flex-basis: 10%".to_owned(),
        ),
        (
            "flex: CALC(calc(10px) * 2)",
            "flex-grow: 1; flex-shrink: 1; flex-basis: 20px".to_owned(),
        ),
        (
            "flex: calc(10px",
            "flex-grow: 1; flex-shrink: 1; flex-basis: 10px".to_owned(),
        ),
        ("font: calc(50%) serif", font("50%", "normal")),
        (
            "font: calc(10% + 2px) serif",
            font("calc(10% + 2px)", "normal"),
        ),
        ("font: normal calc(12px) serif", font("12px", "normal")),
        ("font: calc(12px)/1.5 serif", font("12px", "1.5")),
        (
            "font: calc(1em + 2px)/calc(1px + 1em) serif",
            font("calc(1em + 2px)", "calc(1em + 1px)"),
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(expand(source), expected, "{source}");
    }
}

#[test]
fn a_dropped_shorthand_leaves_its_neighbors_and_is_reported_at_its_location() {
    let dropped = [
        "margin: red",
        "padding: -1px",
        "inset: none",
        "border: solid solid",
        "border-top: red blue",
        "border-right: 1px 2px",
        "border-bottom: none none",
        "border-left: dashed",
        "border-width: 10%",
        "border-style: dotted",
        "border-color: red 1px",
        "border-radius: 1px /",
        "flex: 1 2 3",
        "flex-flow: row column",
        "gap: 1px 2px 3px",
        "font: 12px",
        "overflow: overlay",
        "text-decoration: underline red",
        "border-image: 5px",
        "background: url(a b.png)",
        "background-position: auto",
        "transition: opacity 1s, none",
        "animation: ease ease ease",
    ];
    for shorthand in Shorthand::ALL {
        let prefix = format!("{}:", shorthand.name());
        assert!(
            dropped.iter().any(|source| source.starts_with(&prefix)),
            "{}",
            shorthand.name()
        );
    }
    for value in dropped {
        let source = format!("top: 1px;\n\t {value} !important;\n  left: 2px");
        let (block, diagnostics) = parse_declarations(&source, Location { line: 4, column: 7 });
        let names: Vec<&str> = block
            .declarations
            .iter()
            .map(|d| d.property.name())
            .collect();
        assert_eq!(names, ["top", "left"], "{source}");
        let [diagnostic] = &diagnostics[..] else {
            panic!("{source}: {diagnostics:?}");
        };
        assert_eq!(
            diagnostic.location,
            Location { line: 5, column: 3 },
            "{source}"
        );
        let name = value.split(':').next().unwrap();
        assert!(diagnostic.message.contains(name), "{source}: {diagnostic}");
    }
}

#[test]
fn a_shorthand_parses_again_after_substitution() {
    let values = parse_shorthand(Shorthand::FlexFlow, "column wrap").unwrap();
    let names: Vec<String> = values
        .iter()
        .map(|(property, value)| format!("{}: {}", property.name(), value.to_css()))
        .collect();
    assert_eq!(names, ["flex-direction: column", "flex-wrap: wrap"]);
    assert!(parse_shorthand(Shorthand::Gap, "1px 2px 3px").is_err());
}
