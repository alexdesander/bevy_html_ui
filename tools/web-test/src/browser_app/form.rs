//! The document that the app shows.

use bevy_html_ui::limits::*;

/// `form.html` with content at the limits of depth, which must fit into the
/// smaller stack of a page.
pub fn form() -> String {
    let mut stack = "<div>".repeat(MAX_BOX_DEPTH - 3);
    stack.push_str("<div id='box'>");
    stack.push_str(&"<div>".repeat(MAX_DEPTH - MAX_BOX_DEPTH - 1));
    stack.push_str(&format!(
        "<div id='deep' data-attr-title='{}{}1{}'>",
        "(".repeat(MAX_EXPRESSION_DEPTH - 1),
        "1+".repeat(MAX_EXPRESSION_DEPTH - 1),
        ")".repeat(MAX_EXPRESSION_DEPTH - 1)
    ));
    stack.push_str(&"</div>".repeat(MAX_DEPTH - 2));
    let calc = format!(
        "{}13px{}",
        "calc(".repeat(MAX_CALC_DEPTH),
        ")".repeat(MAX_CALC_DEPTH)
    );
    let selector = format!("{}#deep", "div > ".repeat(MAX_SELECTOR_COMBINATORS));
    include_str!("../form.html")
        .replace("STACK", &stack)
        .replace("CALC", &calc)
        .replace("SELECTOR", &selector)
}
