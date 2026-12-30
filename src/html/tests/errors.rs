//! What is refused, and the place that the error names.

use super::*;

#[test]
fn breaks_in_the_documents_outline_are_errors() {
    assert_error("", 1, 1, "missing `<!DOCTYPE html>`");
    assert_error("<html>", 1, 1, "missing `<!DOCTYPE html>`");
    assert_error("\n x", 2, 2, "missing `<!DOCTYPE html>`");
    assert_error("<!DOCTYPE html>\n<head>", 2, 1, "missing `<html>`");
    assert_error("<!DOCTYPE html><html>\n  <body>", 2, 3, "missing `<head>`");
    assert_error(
        "<!DOCTYPE html><html><head>\n<body>",
        2,
        1,
        "missing `</head>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head></head>\n<div>",
        2,
        1,
        "missing `<body>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head></head><body></body>",
        1,
        48,
        "missing `</html>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head><div>",
        1,
        28,
        "not allowed in `<head>`",
    );
    assert_error(
        "<!DOCTYPE html SYSTEM \"x\">",
        1,
        1,
        "only `<!DOCTYPE html>`",
    );
    assert_error(&document("<!DOCTYPE html>"), 3, 1, "a doctype after");
    assert_error(&document("<body>"), 3, 1, "`<body>` inside `<body>`");
    assert_error(&document("<title>x</title>"), 3, 1, "belongs in `<head>`");
}

#[test]
fn missing_and_mismatched_end_tags_are_errors() {
    assert_error(
        &document("<div><span></div>"),
        3,
        12,
        "`<span>` (opened at 3:6) is missing its `</span>`",
    );
    assert_error(&document("</div>"), 3, 1, "`</div>` closes no open element");
    assert_error(
        &document("<p>x"),
        4,
        1,
        "`<p>` (opened at 3:1) is missing its `</p>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head></head><body><div>",
        1,
        46,
        "ends early: `<div>` (opened at 1:41) is missing",
    );
    assert_error(&document("<br></br>"), 3, 5, "void element");
    assert_error(
        &document("<style>p {}"),
        3,
        1,
        "`<style>` is missing its `</style>`",
    );
    assert_error(&document("</div x>"), 3, 1, "must close with `>`");
}

#[test]
fn markup_a_browser_would_repair_is_an_error() {
    assert_error(&document("<div/>"), 3, 1, "not a void element");
    assert_error(&document("<x-a />"), 3, 1, "not a void element");
    assert_error(
        &document("<div id=a ID=b></div>"),
        3,
        11,
        "duplicate attribute `id`",
    );
    assert_error(
        &document("<div a=\"1\"b=\"2\"></div>"),
        3,
        11,
        "whitespace between",
    );
    assert_error(&document("<div a=></div>"), 3, 8, "value is missing");
    assert_error(&document("<div a=b\"c></div>"), 3, 9, "quote it");
    assert_error(&document("<div a=\"b></div>"), 3, 8, "no closing quote");
    assert_error(&document("<div / a></div>"), 3, 6, "a `/` inside a tag");
    assert_error(&document("<div.x></div.x>"), 3, 2, "not a valid tag name");
    assert_error(&document("a < b"), 3, 3, "a `<` that starts no tag");
    assert_error(
        &document("&foo; x"),
        3,
        1,
        "unknown character reference `&foo;`",
    );
    assert_error(&document("x &amp y"), 3, 3, "end it with `;`");
    assert_error(&document("&#128;"), 3, 1, "windows-1252");
    assert_error(&document("&#0;"), 3, 1, "names no character");
    assert_error(&document("&#xD800;"), 3, 1, "scalar value");
    assert_error(&document("&#99999999999;"), 3, 1, "scalar value");
    assert_error(&document("&#x;"), 3, 1, "starts no character reference");
    assert_error(&document("<!-- a --!>"), 3, 8, "`--!>`");
    assert_error(&document("<!--->"), 3, 1, "not valid comments");
    assert_error(&document("<!-- a"), 3, 1, "no `-->`");
    assert_error(&document("<![CDATA[x]]>"), 3, 1, "only `<!DOCTYPE html>`");
    assert_error(&document("a\0b"), 3, 2, "NUL");
    assert_error(
        &document("<table></table>"),
        3,
        1,
        "`<table>` is not supported",
    );
    assert_error(&document("a<wbr>b"), 3, 2, "`<wbr>` is not supported");
    assert_error(
        &document("<script><!-- </script>"),
        3,
        9,
        "`<!--` inside `<script>`",
    );
}

#[test]
fn content_after_the_body_or_the_document_is_an_error() {
    let source = "<!DOCTYPE html><html><head></head><body></body>\n x</html>";
    assert_error(source, 2, 2, "content after `</body>`");
    let source = "<!DOCTYPE html><html><head></head><body></body><p></p></html>";
    assert_error(source, 1, 48, "content after `</body>`");
    let source = "<!DOCTYPE html><html><head></head><body></body></html>\n\n  x";
    assert_error(source, 3, 3, "content after `</html>`");
    let source = "<!DOCTYPE html><html><head></head><body></body></html><br>";
    assert_error(source, 1, 55, "content after `</html>`");
}

#[test]
fn content_a_browser_would_move_is_an_error() {
    assert_error(
        &document("<p><div></div></p>"),
        3,
        4,
        "`<div>` inside `<p>` (opened at 3:1)",
    );
    assert_error(
        &document("<p><span><ul></ul></span></p>"),
        3,
        10,
        "inside `<p>`",
    );
    assert_error(&document("<p>a<p>b</p></p>"), 3, 5, "`<p>` inside `<p>`");
    assert_error(&document("<p><hr></p>"), 3, 4, "inside `<p>`");
    assert_error(
        &document("<a><span><a></a></span></a>"),
        3,
        10,
        "`<a>` inside `<a>` (opened at 3:1)",
    );
    assert_error(
        &document("<button><button></button></button>"),
        3,
        9,
        "`<button>` inside `<button>`",
    );
    assert_error(
        &document("<ul><li><span><li></li></span></li></ul>"),
        3,
        15,
        "`<li>` inside `<li>`",
    );
    assert_error(
        &document("<ul><li><div><li></li></div></li></ul>"),
        3,
        14,
        "`<li>` inside `<li>`",
    );
    assert_error(
        &document("<h1><h2></h2></h1>"),
        3,
        5,
        "directly inside `<h1>`",
    );
    assert_error(
        "<!DOCTYPE html><html>\n x",
        2,
        2,
        "text directly in `<html>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head></head>&nbsp;",
        1,
        35,
        "text directly in `<html>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head>\n  x",
        2,
        3,
        "text directly in `<head>`",
    );
    // What a browser leaves alone is accepted.
    let body = "<p><button><div></div></button></p><ul><li><ul><li></li></ul></li></ul><h1><span><h2></h2></span></h1><a></a><a></a><div><p></p></div>";
    assert!(parse(&document(body)).is_ok());
}

#[test]
fn errors_display_line_column_and_message() {
    let error = parse("x").err().unwrap();
    assert_eq!(
        error.to_string(),
        "1:1: missing `<!DOCTYPE html>` before text"
    );
}

#[test]
fn columns_count_characters() {
    assert_error(&document("ééé <div/>"), 3, 5, "not a void element");
}

#[test]
fn the_document_ending_early_is_an_error_at_its_end() {
    assert_error(
        "<!-- x -->\n",
        2,
        1,
        "ends early: missing `<!DOCTYPE html>`",
    );
    assert_error("<!DOCTYPE html>", 1, 16, "ends early: missing `<html>`");
    assert_error(
        "<!DOCTYPE html><html>",
        1,
        22,
        "ends early: missing `<head>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head>",
        1,
        28,
        "ends early: missing `</head>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head></head>",
        1,
        35,
        "ends early: missing `<body>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head><title>x",
        1,
        28,
        "`<title>` is missing its `</title>`",
    );
}

#[test]
fn a_script_outside_the_head_and_the_body_is_an_error() {
    assert_error(
        "<!DOCTYPE html><html><script></script><head></head>",
        1,
        22,
        "missing `<head>` before `<script>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head></head><script></script>",
        1,
        35,
        "missing `<body>` before `<script>`",
    );
    assert_error(
        "<!DOCTYPE html><html><head></head><body></body><script></script>",
        1,
        48,
        "content after `</body>`",
    );
}

#[test]
fn columns_do_not_count_a_byte_order_mark() {
    assert_error(
        "\u{FEFF}<!DOCTYPE html><html><head></head><body><div/>",
        1,
        41,
        "not a void element",
    );
}
