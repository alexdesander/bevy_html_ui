//! The tables of the reference pages.

use super::*;
use crate::{
    Location,
    css::{PropertyId, SelectorList, Shorthand, Stylesheet, parse_declarations, parse_value},
    html, limits,
};

const DOM: &str = page!("docs/reference/dom.md");
const ELEMENTS: &str = page!("docs/reference/html.md");
const LIMITS: &str = page!("docs/reference/limits.md");
const PROPERTIES: &str = page!("docs/reference/properties.md");
const SELECTORS: &str = page!("docs/reference/selectors.md");

/// The source files with the public methods of `Dom`.
const DOM_SOURCES: &[&str] = &[
    page!("src/dom/mod.rs"),
    page!("src/dom/attributes.rs"),
    page!("src/dom/inline_style.rs"),
    page!("src/dom/node.rs"),
    page!("src/dom/query.rs"),
    page!("src/dom/state.rs"),
    page!("src/dom/text.rs"),
    page!("src/dom/tree.rs"),
    page!("src/controls/mod.rs"),
    page!("src/controls/checked.rs"),
    page!("src/controls/select.rs"),
    page!("src/controls/text_field.rs"),
    page!("src/controls/value.rs"),
];

/// The cells of all rows of the tables on `page` whose header starts with
/// `| {first} |`.
fn table(page: &str, first: &str) -> Vec<Vec<String>> {
    let header = format!("| {first} |");
    let mut lines = page.lines();
    let mut rows = Vec::new();
    while lines.any(|line| line.starts_with(&header)) {
        rows.extend(
            lines
                .by_ref()
                .skip(1)
                .take_while(|line| line.starts_with('|'))
                .map(|line| {
                    line.trim_matches('|')
                        .split(" | ")
                        .map(|cell| cell.trim().to_owned())
                        .collect()
                }),
        );
    }
    assert!(!rows.is_empty(), "no table headed {header:?}");
    rows
}

/// The names in backquotes in a cell, such as `a` and `b` in `` `a`, `b` ``.
fn names(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

/// The names in the first column of the tables that start with the column
/// `first`. Checks that no name is there twice.
fn first_column(page: &str, first: &str) -> Vec<String> {
    let mut all: Vec<String> = table(page, first)
        .iter()
        .flat_map(|row| {
            names(&row[0])
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(
        all.len(),
        count,
        "a name of the {first:?} table is listed twice"
    );
    all
}

#[test]
fn the_readme_lists_exactly_the_longhand_properties_with_their_inheritance() {
    let mut expected: Vec<String> = PropertyId::LONGHANDS
        .iter()
        .map(|property| property.name().to_owned())
        .collect();
    expected.sort();
    assert_eq!(first_column(PROPERTIES, "Property"), expected);
    for row in table(PROPERTIES, "Property") {
        for name in names(&row[0]) {
            let property = PropertyId::from_name(name).unwrap();
            let inherited = if property.inherited() { "yes" } else { "no" };
            assert_eq!(row[2], inherited, "the inheritance of `{name}`");
        }
    }
}

#[test]
fn every_keyword_in_the_readme_property_table_is_a_value_of_its_properties() {
    for row in table(PROPERTIES, "Property") {
        for property in names(&row[0]) {
            for value in names(&row[1]) {
                let declaration = format!("{property}: {value}");
                let (block, diagnostics) = parse_declarations(&declaration, Location::START);
                assert_eq!(diagnostics, Vec::new(), "`{declaration}`");
                assert_eq!(block.declarations.len(), 1, "`{declaration}`");
            }
        }
    }
}

#[test]
fn the_readme_lists_exactly_the_shorthands() {
    let mut expected: Vec<String> = Shorthand::ALL
        .iter()
        .map(|shorthand| shorthand.name().to_owned())
        .collect();
    expected.sort();
    assert_eq!(first_column(PROPERTIES, "Shorthand"), expected);
}

#[test]
fn every_selector_in_the_readme_parses() {
    for name in first_column(SELECTORS, "Selector") {
        let argument = if name.contains(":nth-") {
            "(2n+1)"
        } else {
            "(.a)"
        };
        // The table escapes `|` for Markdown.
        let selector = name.replace("\\|", "|").replace("()", argument);
        if let Err(error) = SelectorList::parse(&selector) {
            panic!("`{selector}`: {error}");
        }
    }
}

#[test]
fn every_at_rule_in_the_readme_gives_a_rule() {
    for name in first_column(SELECTORS, "At-rule") {
        let css = match name.split(' ').next() {
            Some("@media") => "@media screen { p { color: red } }",
            Some("@import") => "@import url(\"file.css\") screen;",
            Some("@font-face") => "@font-face { font-family: Name; src: url(file.ttf); }",
            Some("@keyframes") => "@keyframes name { from { opacity: 0 } to { opacity: 1 } }",
            Some("@starting-style") => "@starting-style { p { opacity: 0 } }",
            _ => panic!("no sample for `{name}`"),
        };
        let (sheet, diagnostics) = Stylesheet::parse(css, Location::START);
        assert_eq!(diagnostics, Vec::new(), "{name}");
        assert_eq!(sheet.rules.len(), 1, "{name}");
    }
}

#[test]
fn the_readme_lists_exactly_the_supported_elements_and_each_parses() {
    let mut expected: Vec<String> = html::SUPPORTED.iter().map(|&tag| tag.to_owned()).collect();
    expected.sort();
    assert_eq!(first_column(ELEMENTS, "Element"), expected);
    for &tag in html::SUPPORTED {
        let source = match tag {
            "html" | "head" | "body" => continue,
            "br" | "hr" | "img" | "input" | "link" | "meta" => format!("<{tag}>"),
            _ => format!("<{tag}></{tag}>"),
        };
        let (head, body) = match tag {
            "title" | "link" | "style" | "meta" => (source.as_str(), ""),
            _ => ("", source.as_str()),
        };
        let document =
            format!("<!DOCTYPE html><html><head>{head}</head><body>{body}</body></html>");
        let parsed = html::parse(&document).unwrap_or_else(|error| panic!("{tag}: {error}"));
        assert!(
            parsed
                .dom
                .descendants(parsed.dom.root())
                .any(|node| parsed.dom.tag(node) == Some(tag)),
            "{tag}"
        );
    }
}

#[test]
fn the_readme_lists_exactly_the_public_methods_of_dom() {
    let mut expected: Vec<&str> = DOM_SOURCES
        .iter()
        .flat_map(|source| source.lines())
        .filter_map(|line| line.trim_start().strip_prefix("pub fn "))
        .map(|rest| &rest[..rest.find('(').unwrap()])
        .filter(|&name| name != "new")
        .collect();
    expected.sort_unstable();
    let mut listed: Vec<String> = first_column(DOM, "`Dom` method")
        .iter()
        .map(|name| name.split('(').next().unwrap().to_owned())
        .collect();
    listed.sort_unstable();
    assert_eq!(listed, expected);
}

/// The first keyword of each range in the property table, such as
/// "`xx-small` to `xxx-large`", and the keywords that the range leaves out.
const RANGES: &[(&str, &[&str])] = &[
    (
        "xx-small",
        &["x-small", "small", "medium", "large", "x-large", "xx-large"],
    ),
    (
        "ultra-condensed",
        &[
            "extra-condensed",
            "condensed",
            "semi-condensed",
            "semi-expanded",
            "expanded",
            "extra-expanded",
        ],
    ),
];

/// More keywords, from CSS and browsers, that no row of the property table
/// names. A property must not accept one of them silently.
const OTHER_KEYWORDS: &[&str] = &[
    "flow-start",
    "flow-end",
    "self-start",
    "self-end",
    "left",
    "right",
    "auto",
    "scroll",
    "overlay",
    "sticky",
    "grid",
    "contents",
    "list-item",
    "flow-root",
    "dotted",
    "dashed",
    "double",
    "hidden",
    "overline",
    "break-spaces",
    "sub",
    "super",
    "text-top",
    "text-bottom",
    "match-parent",
    "margin-box",
    "text",
    "border-area",
    "repeat",
    "fixed",
    "content",
    "max-content",
    "min-content",
    "fit-content",
    "thicker",
    "math",
];

#[test]
fn every_keyword_a_property_accepts_is_in_its_row_of_the_readme_table() {
    let rows = table(PROPERTIES, "Property");
    let mut candidates: Vec<&str> = rows.iter().flat_map(|row| names(&row[1])).collect();
    for (_, between) in RANGES {
        candidates.extend_from_slice(between);
    }
    candidates.extend_from_slice(OTHER_KEYWORDS);
    let mut missing = Vec::new();
    for row in &rows {
        let mut listed = names(&row[1]);
        for (first, between) in RANGES {
            if listed.contains(first) {
                listed.extend_from_slice(between);
            }
        }
        for property in names(&row[0]) {
            // Any name is a family name, a property's or an animation's.
            if ["font-family", "transition-property", "animation-name"].contains(&property) {
                continue;
            }
            for &keyword in &candidates {
                let id = PropertyId::from_name(property).unwrap();
                if !listed.contains(&keyword) && parse_value(&id, keyword).is_ok() {
                    missing.push(format!("{property}: {keyword}"));
                }
            }
        }
    }
    missing.dedup();
    assert_eq!(missing, Vec::<String>::new(), "accepted, not in the table");
}

/// The value of the limit `name`.
fn limit(name: &str) -> u64 {
    macro_rules! value_of_one_of {
        ($($limit:ident)*) => {
            match name {
                $(stringify!($limit) => limits::$limit as u64,)*
                _ => panic!("the page names an unknown limit `{name}`"),
            }
        };
    }
    value_of_one_of! {
        MAX_INPUT_BYTES
        MAX_CSS_BYTES
        MAX_DEPTH
        MAX_BOX_DEPTH
        MAX_NODES
        MAX_ATTRIBUTES
        MAX_DIAGNOSTICS
        MAX_RULES
        MAX_MATCHED_RULES
        MAX_RULE_NESTING
        MAX_STYLESHEETS
        MAX_BACKGROUND_LAYERS
        MAX_SHADOWS
        MAX_IMAGES
        MAX_PANEL_SIZE
        MAX_TRANSFORM_FUNCTIONS
        MAX_MOTION_LIST
        MAX_EASING_STEPS
        MAX_LINEAR_STOPS
        MAX_KEYFRAMES
        MAX_KEYFRAMES_RULES
        MAX_ANIMATIONS
        MAX_GROUPS
        MAX_GROUP_DEPTH
        MAX_COLOR_STOPS
        MAX_PAINT_ITEMS
        MAX_DECLARATIONS
        MAX_CSS_NESTING
        MAX_CALC_DEPTH
        MAX_SELECTOR_COMBINATORS
        MAX_MATCH_STEPS
        MAX_STYLE_STEPS
        MAX_SUBSTITUTION_BYTES
        MAX_GENERATED_TEXT
        MAX_INLINE_SPANS
        MAX_LAYOUT_STEPS
        MAX_EXPRESSION_BYTES
        MAX_EXPRESSION_DEPTH
        MAX_FORMATTER_ARGUMENTS
        MAX_BOUND_TEXT_BYTES
        MAX_BINDINGS
        MAX_SOURCES
        MAX_LOOP_COPIES
        MAX_LOOP_ENTRIES
        MAX_SNAPSHOT_BYTES
        MAX_SNAPSHOT_VALUES
        MAX_ACTION_ARGUMENTS
        MAX_INPUT_EVENTS
        MAX_QUEUED_EVENTS
        MAX_FIELD_VALUE
        MAX_UNDO_STEPS
        MAX_CLIPBOARD_TEXT
    }
}

#[test]
fn the_readme_lists_exactly_the_limits_with_their_values() {
    let source = page!("src/limits.rs");
    let mut expected: Vec<&str> = source
        .lines()
        .filter_map(|line| line.strip_prefix("pub const "))
        .map(|rest| &rest[..rest.find(':').unwrap()])
        .collect();
    expected.sort();
    let mut listed = Vec::new();
    for row in table(LIMITS, "Limit") {
        // "4 MiB each", "65,536", "64 KiB".
        let text = row[1].replace(',', "");
        let mut words = text.split(' ');
        let number: u64 = words.next().unwrap().parse().unwrap();
        let value = match words.next() {
            Some("MiB") => number << 20,
            Some("KiB") => number << 10,
            _ => number,
        };
        for name in names(&row[0])
            .into_iter()
            .filter(|name| name.starts_with("MAX_"))
        {
            let actual = limit(name);
            assert_eq!(value, actual, "`{name}`");
            listed.push(name.to_owned());
        }
    }
    listed.sort();
    assert_eq!(listed, expected);
}
