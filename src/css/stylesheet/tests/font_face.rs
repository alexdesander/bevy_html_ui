//! `@font-face`.

use super::*;

#[test]
fn font_faces_keep_their_family_and_url_sources_in_order() {
    let (rules, diagnostics) = parse(
        "@font-face {\n  font-family: \"My Font\";\n  src: url(a.woff2) format(\"woff2\"), local(Arial),\n    url(\"b.ttf\") tech(variations) format(truetype), bogus;\n  font-weight: bold;\n  nope: 1;\n}\n\
         @font-face { font-family: Two  Words; src: url(c.ttf) }\n\
         @font-face { src: url(d.ttf) }\n@font-face { font-family: X }\n\
         @font-face x { font-family: Y; src: url(y.ttf) }",
    );
    assert_eq!(
        outline(&rules),
        ["@font-face My Font", "@font-face Two Words"]
    );
    let Rule::FontFace(face) = &rules[0] else {
        panic!()
    };
    assert_eq!(face.sources, ["a.woff2", "b.ttf"]);
    assert_eq!(face.location, Location::START);
    assert_eq!(
        messages(&diagnostics),
        [
            "`local()` fonts are not supported: the entry is left out",
            "invalid entry in `src`: it is left out",
            "the descriptor `font-weight` is not supported in `@font-face`",
            "unknown descriptor `nope` in `@font-face`",
            "`@font-face` without `font-family` or a `url()` in `src` is left out",
            "`@font-face` without `font-family` or a `url()` in `src` is left out",
            "`@font-face` takes nothing before its block: it is left out",
        ]
    );
    assert_eq!(
        diagnostics[0].location,
        Location {
            line: 3,
            column: 38
        }
    );
    assert_eq!(
        diagnostics[1].location,
        Location {
            line: 4,
            column: 53
        }
    );
}

#[test]
fn a_font_family_followed_by_anything_but_a_name_is_invalid() {
    // Chromium drops each of these `font-family` descriptors.
    for family in ["A B 'C'", "A 12", "A, B", "A url(x)"] {
        let (rules, diagnostics) = parse(&format!(
            "@font-face {{ font-family: {family}; src: url(a) }}"
        ));
        assert!(rules.is_empty(), "{family}: {rules:?}");
        assert_eq!(
            messages(&diagnostics)[0],
            "invalid value for `font-family`",
            "{family}"
        );
    }
}

#[test]
fn a_font_family_that_is_a_keyword_is_invalid() {
    // Generic families and CSS-wide keywords are not family names unless
    // quoted, and Chromium drops them.
    for family in ["serif", "inherit", "INITIAL", "sans-serif"] {
        let (rules, _) = parse(&format!(
            "@font-face {{ font-family: {family}; src: url(a) }}"
        ));
        assert!(rules.is_empty(), "{family}: {rules:?}");
    }
    let (rules, _) = parse("@font-face { font-family: \"serif\"; src: url(a) } ");
    assert_eq!(outline(&rules), ["@font-face serif"]);
}

#[test]
fn a_keyword_in_a_font_family_of_several_names_is_invalid_only_as_a_leading_generic_family() {
    // What Chromium 158 keeps of each `font-family` descriptor.
    let valid = [
        ("foo serif", "foo serif"),
        ("inherit foo", "inherit foo"),
        ("foo inherit", "foo inherit"),
        ("default foo", "default foo"),
        ("foo default", "foo default"),
        ("initial initial", "initial initial"),
        ("ui-serif foo", "ui-serif foo"),
        ("fangsong foo", "fangsong foo"),
        ("foo/**/bar", "foo bar"),
        ("ui-serif", "ui-serif"),
        ("emoji", "emoji"),
        ("auto", "auto"),
        ("none", "none"),
        ("normal", "normal"),
        ("-internal-foo", "-internal-foo"),
    ];
    for (family, kept) in valid {
        let (rules, _) = parse(&format!(
            "@font-face {{ font-family: {family}; src: url(a) }}"
        ));
        assert_eq!(outline(&rules), [format!("@font-face {kept}")], "{family}");
    }
    let invalid = [
        "Serif",
        "cursive",
        "fantasy",
        "monospace",
        "system-ui",
        "math",
        "-webkit-body",
        "unset",
        "revert",
        "revert-layer",
        "default",
        "Default",
        "serif foo",
        "system-ui foo",
        "math foo",
        "-WEBKIT-BODY foo",
        "cursive foo",
        "sans-serif sans-serif",
        "foo !important",
        "'A' B",
        "'A' 'B'",
    ];
    for family in invalid {
        let (rules, _) = parse(&format!(
            "@font-face {{ font-family: {family}; src: url(a) }}"
        ));
        assert!(rules.is_empty(), "{family}: {rules:?}");
    }
}
