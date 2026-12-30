//! Style rules, `@media`, `@starting-style`, limits and recovery.

use super::*;
use crate::{
    Viewport,
    diagnostic::LOCATOR_BYTES,
    limits::{
        MAX_CSS_NESTING, MAX_DIAGNOSTICS, MAX_RULE_NESTING, MAX_RULES, MAX_SELECTOR_COMBINATORS,
    },
};

#[test]
fn style_rules_keep_their_selectors_declarations_and_locations() {
    let (rules, diagnostics) = parse("p, .a { color: red; width: 1px }\n\n  #b>c{margin:0}");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let Rule::Style(first) = &rules[0] else {
        panic!("{rules:?}");
    };
    assert_eq!(first.selectors.selectors().len(), 2);
    assert_eq!(first.declarations.declarations.len(), 2);
    assert_eq!(first.location, Location::START);
    let Rule::Style(second) = &rules[1] else {
        panic!("{rules:?}");
    };
    assert_eq!(second.declarations.declarations.len(), 4);
    assert_eq!(second.location, Location { line: 3, column: 3 });
}

#[test]
fn an_invalid_selector_drops_its_whole_rule_and_the_next_rules_stay() {
    let (rules, diagnostics) = parse(
        "p { color: red }\np, :unknown { width: 1px }\ndiv::marker { height: 1px }\n\
         a { top: 0 }\n:is(:unknown, a) { left: 0 }",
    );
    assert_eq!(outline(&rules), ["color", "top", "left"]);
    assert_eq!(
        messages(&diagnostics),
        [
            "unknown pseudo-class `:unknown`: the rule is left out",
            "the pseudo-element `::marker` is not supported: the rule is left out",
            // `:is()` forgives an invalid selector, but it is reported.
            "unknown pseudo-class `:unknown`: the selector is left out",
        ]
    );
    assert_eq!(diagnostics[0].location, Location { line: 2, column: 4 });
    assert_eq!(diagnostics[1].location, Location { line: 3, column: 4 });
    assert_eq!(diagnostics[2].location, Location { line: 5, column: 5 });

    let depth = MAX_CSS_NESTING as usize + 1;
    let deep = format!(
        "{}a{} {{ top: 0 }} b {{ left: 0 }}",
        ":is(".repeat(depth),
        ")".repeat(depth)
    );
    let (rules, diagnostics) = parse(&deep);
    assert_eq!(outline(&rules), ["left"]);
    assert_eq!(
        messages(&diagnostics),
        [format!(
            "a selector nests deeper than {MAX_CSS_NESTING} levels: the rule is left out"
        )]
    );
}

#[test]
fn declarations_in_a_rule_report_problems_at_their_place_in_the_file() {
    let start = Location {
        line: 10,
        column: 5,
    };
    let (sheet, diagnostics) = Stylesheet::parse("a {\n  colr: red;\n  top: 0 }", start);
    assert_eq!(outline(&sheet.rules), ["top"]);
    assert_eq!(messages(&diagnostics), ["unknown property `colr`"]);
    assert_eq!(
        diagnostics[0].location,
        Location {
            line: 11,
            column: 3
        }
    );
}

#[test]
fn unknown_and_unsupported_at_rules_are_skipped_and_the_rules_after_them_kept() {
    let (rules, diagnostics) = parse(
        "@unknown foo { a { color: red } } p { color: red }\n\
         @property --k { syntax: '*' } @supports (display: flex) { a { top: 0 } }\n\
         @namespace svg url(x); @charset \"utf-8\"; @layer x; q { width: 0 }",
    );
    assert_eq!(outline(&rules), ["color", "width"]);
    assert_eq!(
        messages(&diagnostics),
        [
            "unknown at-rule `@unknown`: it is skipped",
            "the at-rule `@property` is not supported",
            "the at-rule `@supports` is not supported",
            "the at-rule `@namespace` is not supported",
            "`@charset` must be the first rule: it is ignored",
            "the at-rule `@layer` is not supported",
        ]
    );
    assert_eq!(diagnostics[0].location, Location::START);
    assert_eq!(diagnostics[1].location, Location { line: 2, column: 1 });
    // A leading `@charset` gives no diagnostic.
    let (rules, diagnostics) = parse("@charset \"utf-8\"; p { color: red }");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(outline(&rules), ["color"]);
}

/// Recorded from Chromium 158: a transition starts from a `@starting-style` that
/// is nested in another one in a style rule. It does not start from one that
/// later declarations of the rule override.
#[test]
fn starting_style_rules_sit_at_the_top_level_in_media_and_in_style_rules() {
    let (rules, diagnostics) = parse(
        "@starting-style { p { opacity: 0 } @media all { q { top: 0 } } }\n\
         @media all { @starting-style { a { color: red } } }\n\
         .x, .y { opacity: 1; @starting-style { opacity: 0; width: 0 } top: 1px; \
         @starting-style { left: 0; @starting-style { right: 0 } } }\n\
         @starting-style { @starting-style { b { left: 0 } } }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        outline(&rules),
        [
            "@starting-style [opacity, @media [top]]",
            "@media [@starting-style [color]]",
            "opacity",
            "@starting-style [opacity]",
            "top",
            "@starting-style [left]",
            "@starting-style [right]",
            "@starting-style [@starting-style [left]]",
        ]
    );
    let (Rule::Style(outer), Rule::StartingStyle(nested)) = (&rules[2], &rules[3]) else {
        panic!("{rules:?}");
    };
    let [Rule::Style(inner)] = &nested[..] else {
        panic!("{nested:?}");
    };
    assert_eq!(inner.selectors, outer.selectors);
    assert_eq!(inner.location, outer.location);
    assert_eq!(inner.declarations.declarations.len(), 2);
    assert_eq!(outer.declarations.declarations.len(), 1);
    let Rule::Style(after) = &rules[4] else {
        panic!("{rules:?}");
    };
    assert_eq!(after.selectors, outer.selectors);
}

/// Each `@starting-style` in a style rule copies the selectors of the rule.
/// Many of them in a rule with many selectors must not take the sheet past its
/// limit.
#[test]
fn starting_style_rules_in_a_style_rule_count_their_copies_of_its_selectors() {
    let selectors: Vec<String> = (0..512).map(|number| format!(".a{number}")).collect();
    let source = format!(
        "{} {{ top: 0; {} }} p {{ top: 0 }}",
        selectors.join(", "),
        "@starting-style { left: 0 } right: 0; ".repeat(200)
    );
    let (rules, diagnostics) = parse(&source);
    let copies: usize = rules
        .iter()
        .map(|rule| match rule {
            Rule::Style(style) => style.selectors.selectors().len(),
            Rule::StartingStyle(rules) => rules.len() * 512,
            _ => 0,
        })
        .sum();
    assert!(copies <= MAX_RULES, "{copies}");
    assert_eq!(
        messages(&diagnostics),
        [format!(
            "a stylesheet holds at most {MAX_RULES} rules: the rest is left out"
        )]
    );
    // The blocks that fit are kept, each with the declarations after it.
    let outline = outline(&rules);
    assert_eq!(outline[..3], ["top", "@starting-style [left]", "right"]);
    assert_eq!(outline.last().unwrap(), "right");
}

/// Chromium 158 animates by a `@keyframes` in `@starting-style` and
/// loads the font of a `@font-face` in it (recorded).
#[test]
fn starting_style_with_a_prelude_is_left_out_and_keeps_font_faces_and_keyframes() {
    let (rules, diagnostics) = parse(
        "@starting-style bad { p { top: 0 } }\n\
         @starting-style { @font-face { font-family: F; src: url(f.ttf) } \
         @keyframes k { } p { top: 0 } }\n\
         a { @starting-style; top: 0 }",
    );
    assert_eq!(
        outline(&rules),
        ["@starting-style [@font-face F, @keyframes k, top]", "top"]
    );
    assert_eq!(
        messages(&diagnostics),
        [
            "`@starting-style` takes nothing before its block: it is left out",
            "`@starting-style` in a style rule takes only a block: it is left out",
        ]
    );
    // In a `style` attribute it is not allowed.
    let (block, diagnostics) =
        crate::css::parse_declarations("@starting-style { top: 0 } left: 0", Location::START);
    assert_eq!(block.declarations.len(), 1);
    assert_eq!(
        messages(&diagnostics),
        ["at-rules are not allowed among declarations"]
    );
}

#[test]
fn media_rules_hold_their_query_and_nested_rules() {
    let (rules, diagnostics) = parse(
        "@media screen and (min-width: 500px) { p { color: red } @media (max-width: 1px) { a { top: 0 } } }\n\
         @MEDIA print { b { width: 0 } } @media { c { height: 0 } }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        outline(&rules),
        [
            "@media [color, @media [top]]",
            "@media [width]",
            "@media [height]"
        ]
    );
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    };
    let queries: Vec<bool> = rules
        .iter()
        .map(|rule| match rule {
            Rule::Media(media) => media.query.matches(&viewport),
            _ => panic!("{rule:?}"),
        })
        .collect();
    assert_eq!(queries, [true, false, true]);
}

#[test]
fn an_invalid_media_query_never_matches_and_its_rules_are_still_parsed() {
    let (rules, diagnostics) = parse("@media screen and { p { color: red } }");
    assert_eq!(outline(&rules), ["@media [color]"]);
    assert_eq!(
        messages(&diagnostics),
        ["invalid media query: it never matches"]
    );
    assert_eq!(diagnostics[0].location, Location { line: 1, column: 8 });
    let Rule::Media(media) = &rules[0] else {
        panic!()
    };
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    };
    assert!(!media.query.matches(&viewport));
}

#[test]
fn a_rule_with_an_invalid_selector_and_no_block_reports_only_its_selector_problem() {
    for (source, offset) in [("p:x", 1), ("a {} p, :", 8), ("@media all { p:x }", 14)] {
        let (_, diagnostics) = parse(source);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].location.column as usize,
            offset + 1,
            "{source}"
        );
    }
}

#[test]
fn rule_locations_and_selector_problems_count_from_the_start_location() {
    let start = Location {
        line: 10,
        column: 5,
    };
    let (sheet, diagnostics) =
        Stylesheet::parse("a, p:x { top: 0 } b { top: 0 }\n  @x; c { left: 0 }", start);
    assert_eq!(outline(&sheet.rules), ["top", "left"]);
    let Rule::Style(first) = &sheet.rules[0] else {
        panic!("{:?}", sheet.rules);
    };
    assert_eq!(
        first.location,
        Location {
            line: 10,
            column: 23
        }
    );
    let reported: Vec<Location> = diagnostics.iter().map(|d| d.location).collect();
    assert_eq!(
        reported,
        [
            Location {
                line: 10,
                column: 9
            },
            Location {
                line: 11,
                column: 3
            }
        ],
        "{diagnostics:?}"
    );
}

#[test]
fn rules_in_a_media_block_recover_as_at_the_top_level() {
    let (rules, diagnostics) = parse(
        "@media all { @unknown x; p:x { top: 0 } @font-face { font-family: A; src: url(a) } \
         a { top: 0 } @import \"x\"; b { left: 0 } }",
    );
    assert_eq!(outline(&rules), ["@media [@font-face A, top, left]"]);
    assert_eq!(
        messages(&diagnostics),
        [
            "unknown at-rule `@unknown`: it is skipped",
            "unknown pseudo-class `:x`: the rule is left out",
            IMPORT_TOO_LATE,
        ]
    );
}

#[test]
fn a_rule_left_out_reports_only_its_error_not_what_its_is_forgave() {
    let (rules, diagnostics) = parse(":is(:x), :y { top: 0 } :is(:z) { left: 0 }");
    assert_eq!(outline(&rules), ["left"]);
    assert_eq!(
        messages(&diagnostics),
        [
            "unknown pseudo-class `:y`: the rule is left out",
            "unknown pseudo-class `:z`: the selector is left out",
        ]
    );
}

#[test]
fn invalid_rules_count_toward_the_rule_limit() {
    let source = format!("{}a {{ top: 0 }}", ":x{}".repeat(MAX_RULES));
    let (rules, _) = parse(&source);
    assert!(rules.is_empty(), "{}", rules.len());
}

#[test]
fn rules_past_the_limit_are_left_out_with_one_diagnostic() {
    let source = "a{}".repeat(MAX_RULES + 10);
    let (rules, diagnostics) = parse(&source);
    assert_eq!(rules.len(), MAX_RULES);
    assert_eq!(diagnostics.len(), 1, "{:?}", &diagnostics[..2]);
    assert!(
        diagnostics[0].message.contains("at most"),
        "{}",
        diagnostics[0]
    );
    assert_eq!(diagnostics[0].location.column as usize, 3 * MAX_RULES + 1);

    // Nested rules count too.
    let source = format!("@media all {{ {} }} b {{}}", "a{}".repeat(MAX_RULES));
    let (rules, diagnostics) = parse(&source);
    let Rule::Media(media) = &rules[0] else {
        panic!()
    };
    assert_eq!(media.rules.len(), MAX_RULES - 1);
    assert_eq!(rules.len(), 1);
    assert_eq!(diagnostics.len(), 1);
}

#[test]
fn media_nested_beyond_the_limit_is_left_out() {
    let nested = |depth: usize| {
        format!(
            "{}p {{ color: red }}{} q {{ top: 0 }}",
            "@media all { ".repeat(depth),
            " }".repeat(depth)
        )
    };
    let (rules, diagnostics) = parse(&nested(MAX_RULE_NESTING));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(rules.len(), 2);
    let (rules, diagnostics) = parse(&nested(MAX_RULE_NESTING + 1));
    assert_eq!(rules.len(), 2);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics[0].message.contains("nests deeper"),
        "{}",
        diagnostics[0]
    );
    let mut rule = &rules[0];
    for _ in 0..MAX_RULE_NESTING - 1 {
        let Rule::Media(media) = rule else { panic!() };
        rule = &media.rules[0];
    }
    let Rule::Media(innermost) = rule else {
        panic!()
    };
    assert!(innermost.rules.is_empty());
    // Far beyond any limit, nothing overflows the stack.
    let (rules, _) = parse(&nested(100_000));
    assert_eq!(outline(&rules[1..]), ["top"]);
}

#[test]
fn malformed_sheets_recover_as_the_syntax_standard_says() {
    let (rules, diagnostics) = parse("<!-- p { color: red } -->\n} a { top: 0 }\nb { left: 0 \n");
    // A stray `}` makes the selector of the rule it starts invalid.
    assert_eq!(outline(&rules), ["color", "left"]);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let (rules, diagnostics) = parse("a { color: red } b");
    assert_eq!(outline(&rules), ["color"]);
    assert_eq!(messages(&diagnostics), ["invalid rule: it is left out"]);
    let (rules, _) = parse("\u{FEFF}a { color: red }");
    assert_eq!(outline(&rules), ["color"]);
    let (rules, _) = parse(&format!(
        "{} b {{ top: 0 }}",
        "a ".repeat(MAX_SELECTOR_COMBINATORS + 2)
    ));
    assert!(rules.is_empty());
}

/// The bytes the locators walk for the locations of `source`'s parse.
fn located(source: &str) -> usize {
    LOCATOR_BYTES.set(0);
    parse(source);
    LOCATOR_BYTES.get()
}

#[test]
fn locations_are_found_in_one_walk_whatever_order_the_problems_come_in() {
    let rules = [
        // A warning inside the selectors, then the rule's own location.
        ":is(:x) { top: 0 }\n",
        ":is(:x, a) { colr: red; --a: var(--b); margin: var(--m); top: 0 !important x }\n",
        // A warning inside the query, then the rule's own location.
        "@import \"a.css\" screen and;\n",
        "@import \"a.css\" screen and {}\n",
        // Problems inside the block, then the rule left out.
        "@font-face { nope: 1; src: local(a), bogus }\n",
        // A warning inside the prelude, then a rule without a block.
        "@media screen and;\n",
        "@media all { :is(:x); @media not; a { b: c } }\n",
        "@media all { @font-face { nope: 1 } @media (;) { } }\n",
    ];
    for rule in rules {
        let source = rule.repeat(2000);
        let walked = located(&source);
        assert!(
            walked <= 2 * source.len(),
            "{rule}: {walked} for {}",
            source.len()
        );
    }
    let source = rules.concat().repeat(500);
    let walked = located(&source);
    assert!(walked <= 2 * source.len(), "{walked} for {}", source.len());
}

#[test]
fn diagnostics_and_input_size_are_bounded() {
    let (rules, diagnostics) = parse(&"@x;".repeat(MAX_DIAGNOSTICS + 5));
    assert!(rules.is_empty());
    assert_eq!(diagnostics.len(), MAX_DIAGNOSTICS);
    let (rules, diagnostics) = parse(&format!("a {{}}{}", " ".repeat(MAX_CSS_BYTES)));
    assert!(rules.is_empty());
    assert_eq!(diagnostics.len(), 1);
}
