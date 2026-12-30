//! The elements that HTML knows, and what the parser does with each.
//!
//! The parser accepts the elements in [`SUPPORTED`]. It skips `script`, and
//! keeps an element that HTML does not know as an inline element without a
//! meaning. It refuses every other element in [`KNOWN`].

/// The elements that this UI supports.
pub(crate) const SUPPORTED: &[&str] = &[
    "html", "head", "title", "link", "style", "meta", "body", "div", "p", "h1", "h2", "h3", "h4",
    "h5", "h6", "ul", "ol", "li", "hr", "section", "header", "footer", "nav", "main", "article",
    "aside", "span", "a", "strong", "em", "b", "i", "u", "s", "small", "button", "br", "img",
    "input", "textarea", "select", "option", "label", "progress",
];

/// The elements that HTML knows, without `script`, sorted for a binary
/// search.
///
/// Those that are not in [`SUPPORTED`] are refused rather than kept as
/// unknown elements, because a browser parses or renders them in ways of
/// their own.
#[rustfmt::skip]
pub(super) const KNOWN: &[&str] = &[
    "a", "abbr", "acronym", "address", "applet", "area", "article", "aside", "audio", "b", "base",
    "basefont", "bdi", "bdo", "bgsound", "big", "blink", "blockquote", "body", "br", "button",
    "canvas", "caption", "center", "cite", "code", "col", "colgroup", "data", "datalist", "dd",
    "del", "details", "dfn", "dialog", "dir", "div", "dl", "dt", "em", "embed", "fieldset",
    "figcaption", "figure", "font", "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4",
    "h5", "h6", "head", "header", "hgroup", "hr", "html", "i", "iframe", "image", "img", "input",
    "ins", "isindex", "kbd", "keygen", "label", "legend", "li", "link", "listing", "main", "map",
    "mark", "marquee", "math", "menu", "menuitem", "meta", "meter", "nav", "nobr", "noembed",
    "noframes", "noscript", "object", "ol", "optgroup", "option", "output", "p", "param",
    "picture", "plaintext", "pre", "progress", "q", "rb", "rp", "rt", "rtc", "ruby", "s", "samp",
    "search", "section", "select", "selectedcontent", "slot", "small", "source", "span", "strike",
    "strong", "style", "sub", "summary", "sup", "svg", "table", "tbody", "td", "template",
    "textarea", "tfoot", "th", "thead", "time", "title", "tr", "track", "tt", "u", "ul", "var",
    "video", "wbr", "xmp",
];

/// The void elements, which have neither an end tag nor content.
pub(super) const VOID: &[&str] = &[
    "area", "br", "embed", "hr", "img", "input", "keygen", "link", "meta", "param", "source",
    "track", "wbr",
];

/// The elements whose start tag closes an open `<p>` in a browser.
pub(super) const CLOSES_P: &[&str] = &[
    "article", "aside", "div", "footer", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li",
    "main", "nav", "ol", "p", "section", "ul",
];

/// The open elements that end a browser's search for an open `<li>`: HTML's
/// special elements other than `address`, `div` and `p`.
pub(super) const STOPS_LI: &[&str] = &[
    "article", "aside", "body", "button", "footer", "h1", "h2", "h3", "h4", "h5", "h6", "header",
    "html", "li", "main", "nav", "ol", "section", "ul",
];

/// Whether `tag` is a heading. A browser closes a heading when another one
/// starts directly inside it.
pub(super) fn is_heading(tag: &str) -> bool {
    matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// Whether `name` is an attribute whose value is a binding expression.
pub(crate) fn is_binding_attribute(name: &str) -> bool {
    matches!(
        name,
        "data-if" | "data-for" | "data-show" | "data-value" | "data-checked"
    ) || ["data-class-", "data-style-", "data-attr-", "data-on-"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}
