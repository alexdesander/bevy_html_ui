//! Character references, line breaks and names.

use super::*;

#[test]
fn character_references_are_decoded_in_text_and_attributes() {
    assert_eq!(
        body_tree(
            "<a title=\"&lt;&#65;&#x42;&quot;\" href=x&amp;y>&copy; &amp; &nbsp;&#x1F600; a & b</a>"
        ),
        "\"\\n\"\na [href=\"x&y\" title=\"<AB\\\"\"]\n  \"© & \u{A0}😀 a & b\"\n\"\\n\""
    );
}

#[test]
fn line_breaks_are_normalized() {
    let source = "<!DOCTYPE html>\r\n<html><head></head><body a=\"1\r2\">x\r\ny\rz</body></html>";
    assert_eq!(
        tree(source),
        "html\n  head\n  body [a=\"1\\n2\"]\n    \"x\\ny\\nz\"\n"
    );
    assert_error(
        "<!DOCTYPE html>\r\n<html>\r\n<head>\rx",
        4,
        1,
        "text directly in `<head>`",
    );
}

#[test]
fn names_are_stored_in_lowercase_and_values_verbatim() {
    assert_eq!(
        body_tree("<DIV ID=A Class='X y' DATA-Q = \" a\tB \" Hidden>x</dIV>"),
        "\"\\n\"\ndiv#A.X.y [data-q=\" a\\tB \" hidden=\"\"]\n  \"x\"\n\"\\n\""
    );
}

#[test]
fn character_references_at_the_edges_of_what_is_accepted() {
    assert_eq!(
        body_tree("&#9;&#xa;&#12;&#xFFFD;&#x10FFFD;&#X41;&;& &"),
        "\"\\n\\t\\n\\f\u{FFFD}\u{10FFFD}A&;& &\\n\""
    );
    for (reference, problem) in [
        ("&#13;", "control character"),
        ("&#x1F;", "control character"),
        ("&#x7F;", "control character"),
        ("&#x9F;", "windows-1252"),
        ("&#xFDD0;", "noncharacter"),
        ("&#xFFFF;", "noncharacter"),
        ("&#x10FFFF;", "noncharacter"),
        ("&#x110000;", "scalar value"),
        ("&Amp;", "unknown character reference"),
        ("&#65", "lacks its `;`"),
    ] {
        assert_error(&document(&format!("x {reference}")), 3, 3, problem);
    }
}
