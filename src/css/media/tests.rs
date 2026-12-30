use super::*;
use crate::limits::MAX_CSS_NESTING;

fn viewport(width: f32, height: f32) -> Viewport {
    Viewport {
        width,
        height,
        scale: 1.0,
    }
}

fn matches(query: &str, width: f32, height: f32) -> bool {
    let (list, _) = MediaQueryList::parse(query, Location::START);
    list.matches(&viewport(width, height))
}

#[test]
fn width_and_height_match_in_every_form() {
    let cases = [
        ("(width: 800px)", true),
        ("(width: 801px)", false),
        ("(min-width: 800px)", true),
        ("(min-width: 801px)", false),
        ("(max-width: 799px)", false),
        ("(MAX-WIDTH: 50EM)", true),
        ("(height: 600px)", true),
        ("(min-height: 37.5rem)", true),
        ("(max-height: 599.5px)", false),
        ("(width)", true),
        ("(height)", true),
        ("(width > 799px)", true),
        ("(width > 800px)", false),
        ("(width >= 800px)", true),
        ("(width < 801px)", true),
        ("(width <= 800px)", true),
        ("(width = 800px)", true),
        ("(800px = width)", true),
        ("(700px < width)", true),
        ("(800px < width)", false),
        ("(900px > width)", true),
        ("(700px < width < 900px)", true),
        ("(700px < width <= 800px)", true),
        ("(800px < width < 900px)", false),
        ("(900px > width >= 800px)", true),
        ("(500px <= height <= 600px)", true),
        ("(min-width: 100vw)", true),
        ("(min-width: 101vw)", false),
        ("(max-width: 100vmax)", true),
        ("(min-height: 100vmin)", true),
        ("(min-width: 8.3333in)", true),
        ("(min-width: 0)", true),
        ("(min-width: 600pt)", true),
        ("(min-width: 601pt)", false),
    ];
    for (query, expected) in cases {
        assert_eq!(matches(query, 800.0, 600.0), expected, "{query}");
    }
    assert!(matches("(width)", 1.0, 1.0));
    assert!(!matches("(width)", 0.0, 1.0));
}

#[test]
fn types_and_or_not_and_lists_combine_as_the_standard_says() {
    let cases = [
        ("", true),
        ("all", true),
        ("SCREEN", true),
        ("print", false),
        ("tv", false),
        ("not print", true),
        ("not screen", false),
        ("only screen", true),
        ("screen and (min-width: 500px)", true),
        ("screen and (min-width: 900px)", false),
        ("not screen and (min-width: 900px)", true),
        ("print and (min-width: 500px)", false),
        ("not print and (min-width: 500px)", true),
        ("(min-width: 500px) and (max-width: 900px)", true),
        ("(min-width: 500px) and (max-width: 700px)", false),
        (
            "(min-width: 500px) and (min-height: 500px) and (max-height: 700px)",
            true,
        ),
        ("(max-width: 500px) or (min-height: 500px)", true),
        ("(max-width: 500px) or (max-height: 500px)", false),
        ("not (max-width: 500px)", true),
        ("not (min-width: 500px)", false),
        ("((min-width: 500px) and (not (max-width: 600px)))", true),
        ("print, (min-width: 500px)", true),
        ("print, (min-width: 900px)", false),
        ("print, screen", true),
    ];
    for (query, expected) in cases {
        assert_eq!(matches(query, 800.0, 600.0), expected, "{query}");
    }
}

#[test]
fn unknown_features_and_values_never_match_not_even_negated() {
    for query in [
        "(orientation: landscape)",
        "not (orientation: landscape)",
        "(color)",
        "not (color)",
        "(width: 10)",
        "(width: 10%)",
        "(min-width: red)",
        "(min-width)",
        "not (min-width)",
        "screen and (hover: hover)",
        "(foo bar baz)",
        "func(x)",
        "(color) and (min-width: 1px)",
        "(400px < color < 900px)",
        "(width < 1px > 2px)",
    ] {
        assert!(!matches(query, 800.0, 600.0), "{query}");
    }
    // An `or` with a true part is true even if another part is unknown.
    assert!(matches("(color) or (min-width: 1px)", 800.0, 600.0));
    assert!(!matches("(color) or (min-width: 1000px)", 800.0, 600.0));
}

#[test]
fn a_query_that_breaks_the_grammar_never_matches_and_the_others_stay() {
    let invalid = [
        "screen and",
        "and (min-width: 1px)",
        "screen (min-width: 1px)",
        "(min-width: 1px) and (max-width: 2000px) or (color)",
        "not",
        "only",
        "not and",
        "screen and not (min-width: 1px) and (color)",
        "(1px < width)(2px < width)",
        "screen and (min-width: 1px) or (max-width: 1px)",
        "not not screen",
        "layer",
        "1px",
        "only (min-width: 1px)",
    ];
    for query in invalid {
        let (list, diagnostics) = MediaQueryList::parse(query, Location::START);
        assert_eq!(list.queries, [MediaQuery::Invalid], "{query}");
        assert_eq!(diagnostics.len(), 1, "{query}");
        assert!(!list.matches(&viewport(800.0, 600.0)), "{query}");
        let negated = format!("not all, {query}");
        assert!(!matches(&negated, 800.0, 600.0), "{negated}");
        let listed = format!("{query}, screen");
        assert!(matches(&listed, 800.0, 600.0), "{listed}");
    }
    let (_, diagnostics) =
        MediaQueryList::parse("screen,\n  print and", Location { line: 3, column: 7 });
    assert_eq!(diagnostics[0].location, Location { line: 4, column: 3 });
    assert_eq!(
        diagnostics[0].message,
        "invalid media query: it never matches"
    );
}

#[test]
fn the_media_attributes_of_a_parsed_document_parse_and_match() {
    let source = "<!DOCTYPE html>\n<html><head>\
        <style media=\"screen and (min-width: 500px)\">a{}</style>\
        <link rel=stylesheet href=a.css media=\"PRINT , (max-width:&#x20;900px)\">\
        <style media=\"\">b{}</style>\
        <style media=\"print, (max-width: 400px)\">c{}</style>\
        <style media=\"screen and\">d{}</style>\
        </head><body></body></html>";
    let parsed = crate::html::parse(source).unwrap();
    let results: Vec<(bool, usize)> = parsed
        .styles
        .iter()
        .map(|style| {
            let (crate::html::StyleSource::Link {
                media: Some(media),
                location,
                ..
            }
            | crate::html::StyleSource::Inline {
                media: Some(media),
                location,
                ..
            }) = style
            else {
                panic!("{style:?}");
            };
            let (list, diagnostics) = MediaQueryList::parse(media, *location);
            (list.matches(&viewport(800.0, 600.0)), diagnostics.len())
        })
        .collect();
    assert_eq!(
        results,
        [(true, 0), (true, 0), (true, 0), (false, 0), (false, 1)]
    );
}

#[test]
fn a_query_nested_beyond_the_limit_never_matches() {
    let deep = |depth: usize| {
        format!(
            "{}(min-width: 1px){}",
            "(".repeat(depth - 1),
            ")".repeat(depth - 1)
        )
    };
    let fits = deep(MAX_CSS_NESTING as usize);
    assert!(matches(&fits, 800.0, 600.0));
    assert!(MediaQueryList::parse(&fits, Location::START).1.is_empty());
    for depth in [MAX_CSS_NESTING as usize + 1, 10_000] {
        let query = format!("screen, {}, print", deep(depth));
        let (list, diagnostics) = MediaQueryList::parse(&query, Location::START);
        assert_eq!(list.queries.len(), 3, "{depth}");
        assert_eq!(list.queries[1], MediaQuery::Invalid, "{depth}");
        assert_eq!(diagnostics.len(), 1, "{depth}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].message,
            format!("a media query nests deeper than {MAX_CSS_NESTING} levels: it never matches")
        );
        assert_eq!(diagnostics[0].location, Location { line: 1, column: 9 });
        assert!(!matches(&deep(depth), 800.0, 600.0));
    }
}
