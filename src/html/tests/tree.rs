//! The tree that a document gives.

use super::*;
use crate::html::vocabulary::KNOWN;

#[test]
fn a_full_document_parses_into_the_tree_a_browser_builds() {
    let source = "\u{FEFF}<!-- before -->\n<!doctype HTML >\n<HTML lang=en>\n<head>\n<meta charset=\"utf-8\">\n<title> A \n title </title>\n<link rel=\"Preload stylesheet\" href=\" a.css \">\n<style>p { color: red }</style>\n</head>\n<body class='main page'>\n<p id=first>One <b>two</b><!-- c --> three</p>\n</body>\n</html>\n";
    let parsed = parse(source).unwrap();
    assert_eq!(
        dump::tree(&parsed.dom),
        r#"html [lang="en"]
  head
    "\n"
    meta [charset="utf-8"]
    "\n"
    title
      " A \n title "
    "\n"
    link [href=" a.css " rel="Preload stylesheet"]
    "\n"
    style
      "p { color: red }"
    "\n"
  "\n"
  body.main.page
    "\n"
    p#first
      "One "
      b
        "two"
      " three"
    "\n\n\n"
"#
    );
    assert_eq!(parsed.title.as_deref(), Some("A title"));
    assert_eq!(
        parsed.styles,
        [
            StyleSource::Link {
                href: "a.css".to_owned(),
                media: None,
                location: Location { line: 8, column: 1 },
            },
            StyleSource::Inline {
                css: "p { color: red }".to_owned(),
                media: None,
                location: Location { line: 9, column: 8 },
            },
        ]
    );
    assert!(parsed.warnings.is_empty());
    assert!(!parsed.dom.is_dirty());
}

#[test]
fn every_supported_element_parses() {
    let mut body = String::new();
    for tag in [
        "div",
        "span",
        "p",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "a",
        "strong",
        "em",
        "b",
        "i",
        "u",
        "s",
        "small",
        "ul",
        "ol",
        "li",
        "section",
        "header",
        "footer",
        "nav",
        "main",
        "article",
        "aside",
        "button",
        "x-gauge",
        "blink-tag",
    ] {
        body.push_str(&format!("<{tag}>{tag}</{tag}>"));
    }
    body.push_str("<br><hr><br/><link rel=icon><meta name=x><style></style>");
    let parsed = parse(&document(&body)).unwrap();
    let dom = &parsed.dom;
    let tags: Vec<&str> = dom
        .children(dom.body().unwrap())
        .filter_map(|node| dom.tag(node))
        .collect();
    assert_eq!(tags.len(), 36);
    assert_eq!(tags[..2], ["div", "span"]);
    assert_eq!(
        tags[28..],
        [
            "x-gauge",
            "blink-tag",
            "br",
            "hr",
            "br",
            "link",
            "meta",
            "style"
        ]
    );
    assert_eq!(parsed.styles.len(), 1);
}

#[test]
fn scripts_are_skipped_with_a_warning() {
    let source = "<!DOCTYPE html><html><head><script src=a.js></script></head><body>a<script>if (a </b) {}</SCRIPT >b</body></html>";
    let parsed = parse(source).unwrap();
    assert_eq!(
        dump::tree(&parsed.dom),
        "html\n  head\n  body\n    \"a\"\n    \"b\"\n"
    );
    let warnings: Vec<String> = parsed.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        [
            "1:28: `<script>` is not supported and was skipped",
            "1:68: `<script>` is not supported and was skipped",
        ]
    );
}

#[test]
fn whitespace_is_kept_where_a_browser_keeps_it() {
    let source = " \n<!DOCTYPE html> \n<html> \n<head> <title>t</title> </head> \n<body> \n<div> </div>&#32;\n</body> \n<!-- x --> </html> \n";
    assert_eq!(
        tree(source),
        r#"html
  head
    " "
    title
      "t"
    " "
  " \n"
  body
    " \n"
    div
      " "
    " \n \n  \n"
"#
    );
    // After `</body>` whitespace starts a new text node when the body
    // ends in an element or a comment.
    let source = "<!DOCTYPE html><html><head></head><body><p></p>\n<!-- --></body>\n</html>";
    assert_eq!(
        tree(source),
        "html\n  head\n  body\n    p\n    \"\\n\"\n    \"\\n\"\n"
    );
    let source = "<!DOCTYPE html><html><head></head><body><p></p></body>\n</html>";
    assert_eq!(tree(source), "html\n  head\n  body\n    p\n    \"\\n\"\n");
}

#[test]
fn style_text_is_raw_and_title_text_is_decoded() {
    let source = "<!DOCTYPE html><html><head><title>a &amp; <b> b</title><title>second</title><style>a > b { content: \"&amp;\" } </b></styles></STYLE ></head><body></body></html>";
    let parsed = parse(source).unwrap();
    assert_eq!(
        dump::tree(&parsed.dom),
        "html\n  head\n    title\n      \"a & <b> b\"\n    title\n      \"second\"\n    style\n      \"a > b { content: \\\"&amp;\\\" } </b></styles>\"\n  body\n"
    );
    assert_eq!(parsed.title.as_deref(), Some("a & <b> b"));
    assert!(matches!(
        &parsed.styles[..],
        [StyleSource::Inline { css, .. }] if css == "a > b { content: \"&amp;\" } </b></styles>"
    ));
    assert_eq!(parse(&document("")).unwrap().title, None);
}

#[test]
fn comments_browsers_accept_are_skipped() {
    assert_eq!(
        body_tree("a<!---->b<!-- c -- d -->e<!--f--->g<!-- <!-- -->h"),
        "\"\\na\"\n\"b\"\n\"e\"\n\"g\"\n\"h\\n\""
    );
}

#[test]
fn the_known_elements_are_sorted_for_their_binary_search() {
    assert!(KNOWN.is_sorted());
}

#[test]
fn a_list_item_in_a_button_in_a_list_item_is_accepted() {
    // `button` stops a browser's search for an open `<li>`.
    assert!(parse(&document("<ul><li><button><li></li></button></li></ul>")).is_ok());
}
