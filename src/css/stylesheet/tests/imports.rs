//! `@import`, and the order of the sheets of a document.

use std::collections::HashMap;

use super::*;
use crate::{ImageBase, Viewport, html::StyleSource, limits::MAX_STYLESHEETS};

#[test]
fn imports_come_first_with_their_url_and_query() {
    let (rules, diagnostics) = parse(
        "@charset \"utf-8\";\n@import url(a.css);\n@import \"b.css\" screen and (min-width: 1px);\n\
         @import url(\"c.css\") print;\np { color: red }\n@import \"late.css\";",
    );
    assert_eq!(
        outline(&rules),
        ["@import a.css", "@import b.css", "@import c.css", "color"]
    );
    assert_eq!(messages(&diagnostics), [IMPORT_TOO_LATE]);
    assert_eq!(diagnostics[0].location, Location { line: 6, column: 1 });
    let Rule::Import(import) = &rules[1] else {
        panic!()
    };
    assert_eq!(import.location, Location { line: 3, column: 1 });
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    };
    let queries: Vec<bool> = rules[..3]
        .iter()
        .map(|rule| match rule {
            Rule::Import(import) => import.query.matches(&viewport),
            _ => panic!("{rule:?}"),
        })
        .collect();
    assert_eq!(queries, [true, true, false]);
}

#[test]
fn imports_that_cannot_apply_are_left_out() {
    let (rules, diagnostics) = parse(
        "@import;\n@import 12;\n@import \"a.css\" layer;\n@import \"b.css\" supports(display: flex);\n\
         @import \"c.css\" { }\n@import \"e.css\";\n@media all { @import \"d.css\"; }",
    );
    assert_eq!(outline(&rules), ["@import e.css", "@media []"]);
    assert_eq!(
        messages(&diagnostics),
        [
            "`@import` must be followed by a URL or a string",
            "`@import` must be followed by a URL or a string",
            "`layer` in `@import` is not supported",
            "`supports()` in `@import` is not supported",
            "`@import` takes no block: it is left out",
            IMPORT_TOO_LATE,
        ]
    );
}

#[test]
fn an_import_after_anything_but_charset_layer_statements_and_imports_is_ignored() {
    // This is a known difference. Chromium 158 keeps an `@import` after a rule
    // that it rejects itself, such as `p, : {}`, and after an unknown at-rule.
    // It is ignored with a diagnostic here, because telling these rules from
    // those that are only not supported here would take a list of all
    // selectors and at-rules that Chromium knows.
    let kept = [
        "@charset \"utf-8\";",
        "@layer a;",
        "@layer a, b;",
        "@layer;",
        "@import \"b.css\";",
        "@import 12;",
        "@import \"b.css\" layer;",
        "@import \"b.css\" { }",
    ];
    let ignored = [
        "p { color: red }",
        "p { bogus: 1 }",
        "p, : {}",
        "::before {}",
        "p:has(a) {}",
        "@media all {}",
        "@media all;",
        "@font-face { font-family: X; src: url(x.ttf) }",
        "@font-face {}",
        "@font-face x {}",
        "@keyframes k {}",
        "@keyframes k;",
        "@layer a {}",
        "@namespace x url(y);",
        "@unknown;",
        "@unknown {}",
    ];
    for (rules, imports) in [(&kept[..], true), (&ignored[..], false)] {
        for rule in rules {
            let (rules, diagnostics) = parse(&format!("{rule}\n@import \"a.css\";"));
            let imported = rules
                .iter()
                .any(|rule| matches!(rule, Rule::Import(import) if import.url == "a.css"));
            assert_eq!(imported, imports, "{rule}");
            let late = messages(&diagnostics).contains(&IMPORT_TOO_LATE);
            assert_eq!(late, !imports, "{rule}: {diagnostics:?}");
        }
    }
}

#[test]
fn comments_cdo_tokens_and_case_do_not_end_the_imports_and_each_late_import_is_reported() {
    let (rules, diagnostics) = parse(
        "<!-- /* c */ --> @LAYER a; @CHARSET \"x\"; @import \"a.css\";\n\
         p { top: 0 } @import \"b.css\"; @import \"c.css\"; q { left: 0 }",
    );
    assert_eq!(outline(&rules), ["@import a.css", "top", "left"]);
    let late: Vec<Location> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.message == IMPORT_TOO_LATE)
        .map(|diagnostic| diagnostic.location)
        .collect();
    assert_eq!(
        late,
        [
            Location {
                line: 2,
                column: 14
            },
            Location {
                line: 2,
                column: 31
            }
        ]
    );
}

/// The sheet `css` parsed, which starts at `start`.
fn parsed(css: &str, start: Location) -> Arc<Stylesheet> {
    Arc::new(Stylesheet::parse(css, start).0)
}

/// Sheets by URL.
fn sheets(sources: &[(&str, &str)]) -> HashMap<String, Arc<Stylesheet>> {
    sources
        .iter()
        .map(|(url, css)| ((*url).to_owned(), parsed(css, Location::START)))
        .collect()
}

/// The sheet of `loaded` at `url` resolved against the directory of
/// `importer`.
fn load_from(
    loaded: &HashMap<String, Arc<Stylesheet>>,
    url: &str,
    importer: Option<&str>,
) -> Option<LoadedSheet> {
    let dir = importer.map_or("", |importer| {
        importer.rfind('/').map_or("", |slash| &importer[..=slash])
    });
    let url = format!("{dir}{url}");
    Some(LoadedSheet {
        sheet: loaded.get(&url)?.clone(),
        url,
    })
}

#[test]
fn imports_are_told_apart_and_cut_by_their_resolved_urls() {
    let loaded = sheets(&[
        ("x.css", "@import 'sub/y.css';   x{}"),
        ("sub/y.css", "@import 'x.css';   y{}"),
        ("sub/x.css", "@import 'y.css';   z{}"),
    ]);
    let sources = [StyleSource::Link {
        href: "x.css".to_owned(),
        media: None,
        location: Location::START,
    }];
    let mut asked = Vec::new();
    let mut load = |url: &str, importer: Option<&str>| {
        asked.push((url.to_owned(), importer.map(str::to_owned)));
        load_from(&loaded, url, importer)
    };
    let (entries, _) = expand_sheets(&sources, &mut load, &mut parsed);
    let asked: Vec<(&str, Option<&str>)> = asked
        .iter()
        .map(|(url, importer)| (url.as_str(), importer.as_deref()))
        .collect();
    // `x.css` in `sub/y.css` is `sub/x.css`, which is no cycle. `y.css` in
    // `sub/x.css` is `sub/y.css` again, which is one.
    assert_eq!(
        asked,
        [
            ("x.css", None),
            ("sub/y.css", Some("x.css")),
            ("x.css", Some("sub/y.css")),
            ("y.css", Some("sub/x.css")),
        ]
    );
    let sheet = |url: &str| loaded[url].clone();
    let order: Vec<Arc<Stylesheet>> = entries.into_iter().map(|entry| entry.sheet).collect();
    assert_eq!(
        order,
        [sheet("sub/x.css"), sheet("sub/y.css"), sheet("x.css")]
    );
}

/// The column of the first style rule of each entry, which names the
/// sheet in these tests, with its number of conditions.
fn sheet_names(entries: &[SheetEntry]) -> Vec<(String, usize)> {
    entries
        .iter()
        .map(|entry| {
            let name = entry
                .sheet
                .rules
                .iter()
                .find_map(|rule| match rule {
                    Rule::Style(style) => Some(style.location.column.to_string()),
                    _ => None,
                })
                .unwrap_or_default();
            (name, entry.conditions.len())
        })
        .collect()
}

#[test]
fn imports_expand_depth_first_before_the_importing_sheet_and_cycles_are_cut() {
    // Each sheet's rule starts at a column that names it.
    let loaded = sheets(&[
        ("a.css", "@import 'b.css'; @import 'c.css' print;      a{}"),
        (
            "b.css",
            "@import 'd.css';                                b{}",
        ),
        (
            "c.css",
            "@import 'a.css';                                     c{}",
        ),
        (
            "d.css",
            "@import 'b.css'; @import 'missing.css';                  d{}",
        ),
    ]);
    let column = |url: &str| {
        sheet_names(&[SheetEntry {
            sheet: loaded[url].clone(),
            conditions: Vec::new(),
            base: ImageBase::Document,
        }])[0]
            .0
            .clone()
    };
    let sources = [
        StyleSource::Link {
            href: "a.css".to_owned(),
            media: Some("screen".to_owned()),
            location: Location::START,
        },
        StyleSource::Inline {
            css: "@import 'd.css'; i{}".to_owned(),
            media: None,
            location: Location::START,
        },
        StyleSource::Link {
            href: "missing.css".to_owned(),
            media: None,
            location: Location::START,
        },
    ];
    let mut asked = Vec::new();
    let mut load = |url: &str, importer: Option<&str>| {
        asked.push((url.to_owned(), importer.map(str::to_owned)));
        load_from(&loaded, url, importer)
    };
    let (entries, diagnostics) = expand_sheets(&sources, &mut load, &mut parsed);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    // Each sheet is asked for with the URL of the sheet that imports it.
    let asked: Vec<(&str, Option<&str>)> = asked
        .iter()
        .map(|(url, importer)| (url.as_str(), importer.as_deref()))
        .collect();
    assert_eq!(
        asked,
        [
            ("a.css", None),
            ("b.css", Some("a.css")),
            ("d.css", Some("b.css")),
            ("b.css", Some("d.css")),
            ("missing.css", Some("d.css")),
            ("c.css", Some("a.css")),
            ("a.css", Some("c.css")),
            ("d.css", None),
            ("b.css", Some("d.css")),
            ("d.css", Some("b.css")),
            ("missing.css", Some("d.css")),
            ("missing.css", None),
        ]
    );
    assert_eq!(
        sheet_names(&entries),
        [
            (column("d.css"), 3),
            (column("b.css"), 2),
            (column("c.css"), 2),
            (column("a.css"), 1),
            (column("b.css"), 2),
            (column("d.css"), 1),
            ("18".to_owned(), 0),
        ]
    );
}

#[test]
fn a_loader_that_never_repeats_a_sheet_still_ends() {
    let mut load = |url: &str, _: Option<&str>| {
        Some(LoadedSheet {
            sheet: parsed("@import 'x.css';", Location::START),
            url: url.to_owned(),
        })
    };
    let sources = [StyleSource::Inline {
        css: "@import 'y.css'; @import 'y.css';".to_owned(),
        media: None,
        location: Location::START,
    }];
    let (entries, diagnostics) = expand_sheets(&sources, &mut load, &mut parsed);
    // `x.css` imports itself, which its URL shows.
    assert_eq!(entries.len(), 5);
    assert_eq!(diagnostics, []);

    let mut fresh = |url: &str, _: Option<&str>| {
        let css = format!("@import '{url}x'; @import '{url}y';");
        Some(LoadedSheet {
            sheet: parsed(&css, Location::START),
            url: url.to_owned(),
        })
    };
    let (entries, diagnostics) = expand_sheets(&sources, &mut fresh, &mut parsed);
    assert_eq!(entries.len(), MAX_STYLESHEETS);
    // There is one diagnostic for the source, however many sheets are left out.
    assert_eq!(
        diagnostics,
        [Diagnostic {
            location: Location::START,
            message: format!(
                "a document takes at most {MAX_STYLESHEETS} stylesheets: the rest is left out"
            ),
        }]
    );
}

#[test]
fn sheets_left_out_past_the_limit_are_said_at_the_source_that_brought_them() {
    let at = |line| Location { line, column: 3 };
    // `<style>`s one short of the limit, then a `<link>` to `css`.
    let sources = |css: &'static str| {
        let mut sources: Vec<StyleSource> = (1..MAX_STYLESHEETS as u32)
            .map(|line| StyleSource::Inline {
                css: String::new(),
                media: None,
                location: at(line),
            })
            .collect();
        sources.push(StyleSource::Link {
            href: css.to_owned(),
            media: None,
            location: at(1000),
        });
        sources
    };
    let mut load = |url: &str, _: Option<&str>| {
        let css = if url == "imports.css" {
            "@import 'more.css';"
        } else {
            ""
        };
        Some(LoadedSheet {
            sheet: parsed(css, Location::START),
            url: url.to_owned(),
        })
    };

    // This is exactly the limit, so nothing is left out.
    let (entries, diagnostics) = expand_sheets(&sources("plain.css"), &mut load, &mut parsed);
    assert_eq!(entries.len(), MAX_STYLESHEETS);
    assert_eq!(diagnostics, []);

    // The linked sheet is kept, the one it imports is not.
    let (entries, diagnostics) = expand_sheets(&sources("imports.css"), &mut load, &mut parsed);
    assert_eq!(entries.len(), MAX_STYLESHEETS);
    assert!(matches!(
        entries.last().unwrap().sheet.rules[..],
        [Rule::Import(_)]
    ));
    assert_eq!(
        diagnostics,
        [Diagnostic {
            location: at(1000),
            message: format!(
                "a document takes at most {MAX_STYLESHEETS} stylesheets: the rest is left out"
            ),
        }]
    );
}

#[test]
fn the_warnings_of_media_attributes_come_back_at_their_sources() {
    let at = |column| Location { line: 7, column };
    let sources = [
        StyleSource::Link {
            href: "a.css".to_owned(),
            media: Some("(min-width: 1px), 5".to_owned()),
            location: at(3),
        },
        StyleSource::Inline {
            css: "a{}".to_owned(),
            media: Some("screen and".to_owned()),
            location: at(40),
        },
    ];
    let mut load = |_: &str, _: Option<&str>| None;
    let (entries, diagnostics) = expand_sheets(&sources, &mut load, &mut parsed);
    assert_eq!(entries.len(), 1);
    let found: Vec<(Location, &str)> = diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.location, diagnostic.message.as_str()))
        .collect();
    let message = "invalid media query: it never matches";
    assert_eq!(found, [(at(3), message), (at(40), message)]);
}
