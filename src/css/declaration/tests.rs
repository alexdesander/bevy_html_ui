use super::*;
use crate::limits::{MAX_CSS_NESTING, MAX_DECLARATIONS, MAX_DIAGNOSTICS};

fn parse(source: &str) -> (Vec<Declaration>, Vec<Diagnostic>) {
    let (block, diagnostics) = parse_declarations(source, Location::START);
    (block.declarations, diagnostics)
}

fn names(declarations: &[Declaration]) -> Vec<&str> {
    declarations.iter().map(|d| d.property.name()).collect()
}

#[test]
fn important_is_parsed_and_applies_to_every_longhand_of_a_shorthand() {
    let (declarations, diagnostics) =
        parse("color: red !important; width: 1px ! IMPORTANT; height: 2px; margin: 0 !important");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let important: Vec<bool> = declarations.iter().map(|d| d.important).collect();
    assert_eq!(important, [true, true, false, true, true, true, true]);
    // Chromium 158 drops these too, also where `var()` or a custom property
    // would keep the text.
    let (declarations, diagnostics) = parse(
        "color: red !important x; width: 1px !imp; height: var(--h) !x; --a: b ! c; \
         --d: e !important f",
    );
    assert!(declarations.is_empty());
    assert_eq!(diagnostics.len(), 5);
}

#[test]
fn unknown_properties_and_trailing_tokens_drop_their_declaration_at_its_location() {
    let (declarations, diagnostics) =
        parse("colr: red;\nwidth: 10px foo;\n  height: 5px;\n  top: 1px;");
    assert_eq!(names(&declarations), ["height", "top"]);
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[0].location, Location::START);
    assert_eq!(diagnostics[0].message, "unknown property `colr`");
    assert_eq!(diagnostics[1].location, Location { line: 2, column: 1 });
    assert_eq!(diagnostics[1].message, "invalid value for `width`");
}

#[test]
fn valid_css_that_the_crate_lacks_is_reported_as_not_supported() {
    let cases = [
        (
            "user-select: none",
            "the property `user-select` is not supported",
        ),
        (
            "cursor: url(a.png), pointer",
            "`url()` is not supported in `cursor`",
        ),
        (
            "cursor: url(\"a.png\") 2 3, auto",
            "`url()` is not supported in `cursor`",
        ),
        ("cursor: url(a.png)", "`url()` is not supported in `cursor`"),
        (
            "cursor: image-set(\"a.png\" 1x), auto",
            "`image-set()` is not supported in `cursor`",
        ),
        (
            "pointer-events: visiblePainted",
            "`visiblePainted` is not supported in `pointer-events`",
        ),
        (
            "animation-composition: add",
            "the property `animation-composition` is not supported",
        ),
        ("display: grid", "`grid` is not supported in `display`"),
        (
            "transition-duration: calc(1s + 500ms)",
            "`calc()` on times is not supported in `transition-duration`",
        ),
        (
            "animation-iteration-count: calc(2)",
            "`calc()` on numbers is not supported in `animation-iteration-count`",
        ),
        (
            "display: inline grid",
            "`inline grid` is not supported in `display`",
        ),
        (
            "display: flow-root block",
            "`flow-root block` is not supported in `display`",
        ),
        (
            "display: block flow list-item",
            "`block flow list-item` is not supported in `display`",
        ),
        (
            "position: sticky",
            "`sticky` is not supported in `position`",
        ),
        (
            "background: src(\"a.png\")",
            "`src()` is not supported in `background`",
        ),
        (
            "content: \"a\" attr(title)",
            "`attr()` is not supported in `content`",
        ),
        (
            "content: counters(a, '.')",
            "`counters()` is not supported in `content`",
        ),
        (
            "content: url(a.png)",
            "`url()` is not supported in `content`",
        ),
        (
            "content: Open-Quote",
            "`Open-Quote` is not supported in `content`",
        ),
        ("width: 12pt", "the unit `pt` is not supported in `width`"),
        (
            "width: min(1px, 2px)",
            "`min()` is not supported in `width`",
        ),
        (
            "width: max-content",
            "`max-content` is not supported in `width`",
        ),
        ("color: lab(50 0 0)", "`lab()` is not supported in `color`"),
        (
            "color: canvastext",
            "`canvastext` is not supported in `color`",
        ),
        ("color: revert", "`revert` is not supported in `color`"),
        (
            "vertical-align: 10px",
            "a length is not supported in `vertical-align`",
        ),
        (
            "flex-grow: calc(1 + 1)",
            "`calc()` on numbers is not supported in `flex-grow`",
        ),
        (
            "flex-shrink: min(1, 2)",
            "`min()` on numbers is not supported in `flex-shrink`",
        ),
        (
            "z-index: calc(1)",
            "`calc()` on numbers is not supported in `z-index`",
        ),
        (
            "order: calc(2)",
            "`calc()` on numbers is not supported in `order`",
        ),
        (
            "line-height: calc(1.5)",
            "`calc()` on numbers is not supported in `line-height`",
        ),
        (
            "font-weight: calc(400)",
            "`calc()` on numbers is not supported in `font-weight`",
        ),
        (
            "font-stretch: calc(50%)",
            "`calc()` on percentages is not supported in `font-stretch`",
        ),
        (
            "color: rgb(calc(1) 2 3)",
            "`calc()` in a color is not supported in `color`",
        ),
        (
            "color: rgba(0, 0, 0, calc(0.5))",
            "`calc()` in a color is not supported in `color`",
        ),
        (
            "color: hsl(calc(120) 50% 50%)",
            "`calc()` in a color is not supported in `color`",
        ),
        (
            "letter-spacing: 10%",
            "a percentage is not supported in `letter-spacing`",
        ),
        (
            "word-spacing: calc(1px + 10%)",
            "a percentage is not supported in `word-spacing`",
        ),
    ];
    for (source, message) in cases {
        let (declarations, diagnostics) = parse(source);
        assert!(declarations.is_empty(), "{source}");
        assert_eq!(diagnostics[0].message, message, "{source}");
    }
    // Of the functions, only images are valid cursors, so only they are not
    // supported rather than invalid.
    let (_, diagnostics) = parse("cursor: rgb(0, 0, 0)");
    assert_eq!(diagnostics[0].message, "invalid value for `cursor`");
}

#[test]
fn malformed_declarations_are_skipped_up_to_the_next_semicolon() {
    let (declarations, diagnostics) =
        parse("color red; width:; @media x { a: b } height: 1px; 12: 3; top: 0; (a;b); left: 0");
    assert_eq!(names(&declarations), ["height", "top", "left"]);
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "expected a declaration `name: value`",
            "invalid value for `width`",
            "at-rules are not allowed among declarations",
            "expected a declaration `name: value`",
            "expected a declaration `name: value`",
        ]
    );
}

#[test]
fn declarations_that_use_var_keep_their_text() {
    let (declarations, diagnostics) = parse(
        "width: var(--w);  color: VAR(--c, red) ;margin: var(--m) 1px; \
         height: calc(var(--x) + 1px) !important",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let expected = |text: &str, shorthand, column| Declared::WithVariables {
        text: text.into(),
        shorthand,
        location: Location { line: 1, column },
    };
    assert_eq!(declarations[0].value, expected("var(--w)", None, 1));
    assert_eq!(declarations[1].value, expected("VAR(--c, red)", None, 19));
    assert_eq!(
        names(&declarations[2..6]),
        ["margin-top", "margin-right", "margin-bottom", "margin-left"]
    );
    for declaration in &declarations[2..6] {
        assert_eq!(
            declaration.value,
            expected("var(--m) 1px", Some(Shorthand::Margin), 41)
        );
    }
    assert_eq!(
        declarations[6].value,
        expected("calc(var(--x) + 1px)", None, 63)
    );
    assert!(declarations[6].important);
}

#[test]
fn custom_properties_keep_their_token_text() {
    let (declarations, diagnostics) = parse(
        "--a:  x  {b; c} [d] (e)  ; --B: 1px !important; --c:; --d: inherit; --e: )x; --f: [}]; \
         --g: (!)",
    );
    assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    assert_eq!(names(&declarations), ["--a", "--B", "--c", "--d", "--g"]);
    let custom = |text: &str, line, column| Declared::Custom {
        text: text.into(),
        location: Location { line, column },
    };
    assert_eq!(declarations[0].value, custom("x  {b; c} [d] (e)", 1, 1));
    assert_eq!(declarations[1].value, custom("1px", 1, 28));
    assert!(declarations[1].important);
    assert_eq!(declarations[2].value, custom("", 1, 49));
    assert_eq!(declarations[3].value, Declared::Keyword(CssWide::Inherit));
    assert_eq!(declarations[4].value, custom("(!)", 1, 88));
}

#[test]
fn css_wide_keywords_apply_to_longhands_and_shorthands() {
    let (declarations, diagnostics) = parse("width: initial; color: UNSET; gap: inherit");
    assert!(diagnostics.is_empty());
    let values: Vec<&Declared> = declarations.iter().map(|d| &d.value).collect();
    assert_eq!(
        values,
        [
            &Declared::Keyword(CssWide::Initial),
            &Declared::Keyword(CssWide::Unset),
            &Declared::Keyword(CssWide::Inherit),
            &Declared::Keyword(CssWide::Inherit),
        ]
    );
    assert!(parse_value(&PropertyId::Width, "initial").is_err());
    assert!(parse_value(&PropertyId::Custom("--x".into()), "1px").is_err());
}

#[test]
fn locations_are_counted_from_where_the_input_starts_in_its_file() {
    let start = Location {
        line: 5,
        column: 10,
    };
    let source = "é: 1; colr: red;\n  wídth: 2;";
    let (block, diagnostics) = parse_declarations(source, start);
    assert!(block.declarations.is_empty());
    let locations: Vec<Location> = diagnostics.iter().map(|d| d.location).collect();
    assert_eq!(
        locations,
        [
            start,
            Location {
                line: 5,
                column: 16,
            },
            Location { line: 6, column: 3 },
        ]
    );
}

#[test]
fn diagnostics_stop_at_the_limit() {
    let source = "x: 1;".repeat(MAX_DIAGNOSTICS + 10);
    let (_, diagnostics) = parse(&source);
    assert_eq!(diagnostics.len(), MAX_DIAGNOSTICS);
    let last = &diagnostics[MAX_DIAGNOSTICS - 1];
    assert!(last.message.contains("further ones are left out"), "{last}");
}

#[test]
fn math_on_lengths_stays_supported_where_numbers_are_not() {
    let (declarations, diagnostics) =
        parse("line-height: calc(1px + 1em); letter-spacing: calc(1px + 10% - 10%)");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(names(&declarations), ["line-height", "letter-spacing"]);
}

#[test]
fn declarations_past_the_limit_end_the_block_with_one_diagnostic() {
    let (declarations, diagnostics) = parse(&"top: 0;".repeat(MAX_DECLARATIONS));
    assert_eq!(declarations.len(), MAX_DECLARATIONS);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let source = format!(
        "{}left: 0; colr: red; right: 0",
        "top: 0;".repeat(MAX_DECLARATIONS)
    );
    let (declarations, diagnostics) = parse(&source);
    assert_eq!(declarations.len(), MAX_DECLARATIONS);
    assert!(declarations.iter().all(|d| d.property == PropertyId::Top));
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let column = "top: 0;".len() * MAX_DECLARATIONS + 1;
    assert_eq!(diagnostics[0].location.column as usize, column);
    assert!(
        diagnostics[0]
            .message
            .contains("the rest of it is left out"),
        "{}",
        diagnostics[0]
    );

    // A shorthand whose longhands do not all fit is left out as a whole.
    let source = format!("{}margin: 0", "top: 0;".repeat(MAX_DECLARATIONS - 2));
    let (declarations, diagnostics) = parse(&source);
    assert_eq!(declarations.len(), MAX_DECLARATIONS - 2);
    assert_eq!(diagnostics.len(), 1);
}

#[test]
fn input_beyond_the_size_limit_is_ignored() {
    let source = format!("width: 1px;{}", " ".repeat(MAX_CSS_BYTES));
    let (declarations, diagnostics) = parse(&source);
    assert!(declarations.is_empty());
    assert_eq!(diagnostics.len(), 1);
    assert!(parse_value(&PropertyId::Width, &source[..source.len() - 11]).is_err());
    let fits = format!("width: 1px;{}", " ".repeat(MAX_CSS_BYTES - 11));
    assert_eq!(parse(&fits).0.len(), 1);
}

#[test]
fn blocks_nested_beyond_the_limit_drop_the_declaration() {
    let depth = MAX_CSS_NESTING as usize;
    let deep = |depth: usize| format!("--x: {}{}; top: 0", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(names(&parse(&deep(depth)).0), ["--x", "top"]);
    let (declarations, diagnostics) = parse(&deep(depth + 1));
    assert_eq!(names(&declarations), ["top"]);
    assert_eq!(diagnostics.len(), 1);
    let (declarations, _) = parse(&deep(100_000));
    assert_eq!(names(&declarations), ["top"]);
}

/// Chromium 158 keeps `width` and `min-height` of this `style` attribute
/// and drops `height` (checked on 2026-11-21).
#[test]
fn a_stray_closing_brace_drops_the_declaration_it_starts() {
    let (declarations, diagnostics) = parse("width: 1px;\n } height: 2px; min-height: 3px");
    assert_eq!(names(&declarations), ["width", "min-height"]);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].location.line, 2);
}

/// What Chromium 158 keeps of each `style` attribute (checked on
/// 2026-11-21): a stray `}`, `)` or `]` starts a declaration that runs to
/// the next `;` outside blocks and strings, a `{` block swallows its `;`,
/// and a `}` inside a value drops that declaration.
#[test]
fn stray_brackets_drop_only_the_declarations_they_start_or_sit_in() {
    let cases: &[(&str, &[&str])] = &[
        ("}width: 1px; height: 2px", &["height"]),
        ("} width: 1px; height: 2px", &["height"]),
        ("}", &[]),
        ("width: 1px; }", &["width"]),
        ("width: 1px; height: 2px; }", &["width", "height"]),
        ("width: 1px; height: 2px }", &["width"]),
        ("width: 1px } ; height: 2px", &["height"]),
        ("width: 1px;}height: 2px;top: 3px", &["width", "top"]),
        ("width: 1px; } ; height: 2px", &["width", "height"]),
        ("width: 1px; }}} height: 2px; top: 3px", &["width", "top"]),
        (
            "width: 1px; } ;; } height: 2px; top: 3px",
            &["width", "top"],
        ),
        ("width: 1px; } --y: 1; height: 2px", &["width", "height"]),
        ("width: 1px; } \"a;b\"; top: 3px", &["width", "top"]),
        ("width: 1px; } (a;b); top: 3px", &["width", "top"]),
        ("width: 1px; } url(a;b); top: 3px", &["width", "top"]),
        (
            "width: 1px; } \"bad\n height: 2px; top: 3px",
            &["width", "top"],
        ),
        (
            "width: 1px; } { height: 2px; } top: 3px; left: 4px",
            &["width", "left"],
        ),
        (
            "width: 1px; } height: {2px; top: 3px}; left: 4px",
            &["width", "left"],
        ),
        ("width: (1px }) ; height: 2px", &["height"]),
        ("width: calc(1px }); height: 2px", &["height"]),
        ("width: [}]; height: 2px", &["height"]),
        ("--x: a } b; height: 2px", &["height"]),
        ("--x: \"}\"; height: 2px", &["--x", "height"]),
        ("width: 1px; /* } */ height: 2px", &["width", "height"]),
        ("{ width: 1px; height: 2px", &[]),
        ("{", &[]),
        ("width: 1px; {", &["width"]),
        (
            "width: 1px; {height: 2px}; min-height: 3px",
            &["width", "min-height"],
        ),
        (
            "width: 1px; {height: 2px} min-height: 3px; top: 4px",
            &["width", "top"],
        ),
        (
            "width: 1px; a { b: c } height: 2px; top: 3px",
            &["width", "top"],
        ),
        ("width: 1px; a { b: c }; top: 3px", &["width", "top"]),
        ("width: 1px; height: { 2px }; top: 3px", &["width", "top"]),
        ("width: 1px; height: 2px {}; top: 3px", &["width", "top"]),
        ("width: 1px; top: { ; left: 2px", &["width"]),
        ("width: 1px; ) height: 2px; top: 3px", &["width", "top"]),
        ("width: 1px; ] height: 2px; top: 3px", &["width", "top"]),
    ];
    for (source, kept) in cases {
        let (declarations, _) = parse(source);
        assert_eq!(names(&declarations), *kept, "{source:?}");
    }

    // One diagnostic per dropped declaration, where it starts.
    let (_, diagnostics) = parse("width: 1px; } ;; }\n  height: 2px; top: 3px");
    let locations: Vec<Location> = diagnostics.iter().map(|d| d.location).collect();
    assert_eq!(
        locations,
        [
            Location {
                line: 1,
                column: 13
            },
            Location {
                line: 1,
                column: 18
            },
        ]
    );
}

/// Chromium 158 drops each of these as invalid (checked on 2026-11-21). A
/// `calc()` of the wrong type in place of a number, an integer or a percentage
/// is therefore reported as invalid, and not as unsupported.
#[test]
fn a_calc_of_the_wrong_type_is_invalid_where_numbers_are_expected() {
    let invalid = [
        "flex-grow: calc(1px + 1%)",
        "flex-shrink: calc(1px)",
        "z-index: calc(1px)",
        "order: calc(10%)",
        "font-weight: calc(50%)",
        "font-weight: calc(1px)",
        "font-stretch: calc(10px)",
        "font-stretch: calc(50% + 10px)",
        "line-height: calc(1.5 + 1px)",
        "color: rgb(calc(10px) 0 0)",
        "color: rgb(calc(1px + 10%) 0 0)",
        "color: rgb(0 0 0 / calc(10px))",
        "color: hsl(calc(10%) 50% 50%)",
        "flex: calc(10px) auto",
        "flex: calc(10px) 1 calc(20px)",
        "font: italic calc(12px) calc(1px) serif",
    ];
    for source in invalid {
        let (declarations, diagnostics) = parse(source);
        assert!(declarations.is_empty(), "{source}");
        let [diagnostic] = &diagnostics[..] else {
            panic!("{source}: {diagnostics:?}");
        };
        assert!(
            diagnostic.message.starts_with("invalid value"),
            "{source}: {diagnostic}"
        );
    }

    // Chromium 158 accepts these. Math on numbers is not supported here.
    for source in [
        "color: rgb(calc(50%) 0 0)",
        "color: rgba(0, 0, 0, calc(50%))",
        "color: hsl(calc(10deg) 50% 50%)",
        "font: 12px/calc(1.5) serif",
        "font: calc(400) 12px serif",
        "flex: 1 calc(2)",
        "flex: calc(10px) calc(1)",
    ] {
        let (declarations, diagnostics) = parse(source);
        assert!(declarations.is_empty(), "{source}");
        assert!(
            diagnostics[0].message.contains("not supported"),
            "{source}: {diagnostics:?}"
        );
    }

    // A `calc()` that is a length or a percentage stays one.
    let (declarations, diagnostics) =
        parse("line-height: calc(10%); line-height: calc(10px); line-height: calc(1px + 10%)");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let values: Vec<String> = declarations
        .iter()
        .map(|d| match &d.value {
            Declared::Value(value) => value.to_css(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(values, ["10%", "10px", "calc(10% + 1px)"]);
}

/// Chromium 158 takes `display: inline flex` as `inline-flex` (checked on
/// 2026-11-21).
#[test]
fn two_keyword_display_values_are_not_reported_as_invalid() {
    for (source, keyword) in [
        ("display: inline flex", "inline-flex"),
        ("display: flex block", "flex"),
        ("display: block flow", "block"),
        ("display: flow-root inline", "inline-block"),
    ] {
        let (declarations, diagnostics) = parse(source);
        assert!(diagnostics.is_empty(), "{source}: {diagnostics:?}");
        let Declared::Value(value) = &declarations[0].value else {
            panic!("{source}: {declarations:?}");
        };
        assert_eq!(value.to_css(), keyword, "{source}");
    }
    for source in [
        "display: inline grid",
        "display: run-in flow",
        "display: table",
    ] {
        let (declarations, diagnostics) = parse(source);
        assert!(declarations.is_empty(), "{source}");
        assert!(
            diagnostics[0].message.contains("not supported"),
            "{source}: {diagnostics:?}"
        );
    }
}

#[test]
fn css_wide_keywords_take_important_and_revert_is_not_supported_anywhere() {
    let (declarations, diagnostics) =
        parse("width: inherit !important; margin: unset ! important; --x: initial !important");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(declarations.len(), 6);
    assert!(declarations.iter().all(|d| d.important));
    assert_eq!(declarations[0].value, Declared::Keyword(CssWide::Inherit));
    assert_eq!(declarations[4].value, Declared::Keyword(CssWide::Unset));
    assert_eq!(declarations[5].value, Declared::Keyword(CssWide::Initial));

    let (declarations, diagnostics) =
        parse("margin: revert; --y: REVERT-LAYER; width: revert 1px; top: 0");
    assert_eq!(names(&declarations), ["top"]);
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "`revert` is not supported in `margin`",
            "`REVERT-LAYER` is not supported in `--y`",
            "invalid value for `width`",
        ]
    );
}

#[test]
fn later_declarations_follow_earlier_ones_in_source_order() {
    let (declarations, _) = parse("width: 1px; margin-left: 2px; margin: 3px; width: 4px");
    assert_eq!(
        names(&declarations),
        [
            "width",
            "margin-left",
            "margin-top",
            "margin-right",
            "margin-bottom",
            "margin-left",
            "width"
        ]
    );
}
