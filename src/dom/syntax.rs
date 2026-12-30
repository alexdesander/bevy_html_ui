//! HTML's rules for white space and for the names of tags and attributes.

use smol_str::SmolStr;

/// Whether `char` is ASCII white space as HTML and CSS define it: tab, line
/// feed, form feed, carriage return or space.
pub(crate) fn is_html_whitespace(char: char) -> bool {
    matches!(char, '\t' | '\n' | '\x0C' | '\r' | ' ')
}

/// The parts of `text` between runs of white space.
pub(crate) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_html_whitespace)
        .filter(|word| !word.is_empty())
}

/// `text` without white space at its ends, and with every run of white space
/// inside replaced by one space.
pub(crate) fn collapse_whitespace(text: &str) -> String {
    words(text).collect::<Vec<_>>().join(" ")
}

/// Whether `tag` is a tag name that the parser and
/// [`Dom::create_element`](super::Dom::create_element) accept.
pub(crate) fn valid_tag(tag: &str) -> bool {
    let mut bytes = tag.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Whether `name` is an attribute name that the parser and
/// [`Dom::set_attribute`](super::Dom::set_attribute) accept.
pub(crate) fn valid_attribute_name(name: &str) -> bool {
    !name.is_empty()
        && !name
            .chars()
            .any(|char| char.is_control() || is_html_whitespace(char) || "\"'<>/=".contains(char))
}

/// `name` in ASCII lowercase, the form in which element and attribute names
/// are stored.
pub(crate) fn lowercase(name: &str) -> SmolStr {
    if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
        name.to_ascii_lowercase().into()
    } else {
        name.into()
    }
}
