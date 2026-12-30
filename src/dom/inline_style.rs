//! Changing single properties in an element's `style` attribute.
//!
//! The attribute stays the only place that holds the declarations: a change
//! rewrites its text, and leaves the text of the other declarations alone.

use cssparser::{CowRcStr, Parser};

use super::{Dom, DomError, NodeId, syntax::is_html_whitespace};
use crate::{
    Diagnostic, Location,
    css::{PropertyId, Shorthand, parse_declarations},
};

impl Dom {
    /// Sets `property` to `value` in an element's `style` attribute.
    ///
    /// The declaration `property: value` is added last, and the declarations
    /// it replaces are removed: those of `property` itself and, for a
    /// shorthand, those of its longhands and of the shorthands for some of
    /// them, as `border-top` is one for some of `border`.
    ///
    /// A shorthand that sets `property` among others stays. The new
    /// declaration wins over it, unless the shorthand is `!important`.
    ///
    /// # Errors
    /// A diagnostic, and no change, if `node` is not an element or if
    /// `property: value` is not one valid declaration. That is so for an
    /// unknown property, an invalid value, and a value that holds a `;` or
    /// an unclosed string, comment or bracket. The location counts from the
    /// start of `property`.
    pub fn set_style_property(
        &mut self,
        node: NodeId,
        property: &str,
        value: &str,
    ) -> Result<(), Diagnostic> {
        self.element_mut(node)
            .map_err(|reason| refusal(reason.to_string()))?;
        let declaration = format!("{property}: {value}");
        check_declaration(&declaration)?;
        let mut text = self.other_declarations(node, property);
        if !text.is_empty() {
            text.push_str("; ");
        }
        text.push_str(&declaration);
        self.set_attribute(node, "style", &text)
            .map_err(|reason| refusal(reason.to_string()))
    }

    /// Removes the declarations of `property` from an element's `style`
    /// attribute: the ones that
    /// [`set_style_property`](Self::set_style_property) would replace. A
    /// shorthand that sets `property` among others stays, and still sets it.
    ///
    /// # Errors
    /// [`DomError::NoSuchNode`] or [`DomError::NotAnElement`].
    pub fn remove_style_property(&mut self, node: NodeId, property: &str) -> Result<(), DomError> {
        self.element_mut(node)?;
        if self.attribute(node, "style").is_none() {
            return Ok(());
        }
        let text = self.other_declarations(node, property);
        self.set_attribute(node, "style", &text)
    }

    /// The declarations of an element's `style` attribute that setting
    /// `property` keeps, joined by `; `. A string, comment or bracket that
    /// the attribute leaves open is closed.
    fn other_declarations(&self, node: NodeId, property: &str) -> String {
        let text = self.attribute(node, "style").unwrap_or("");
        let Segments { segments, closer } = declaration_segments(text);
        let replaced = Replaced::by(property);
        let count = segments.len();
        let mut kept = Vec::new();
        for (index, segment) in segments.into_iter().enumerate() {
            // Only the start is trimmed: white space at the end can be what
            // an escape or a string ends with. A no-break space is no white
            // space in CSS either, but part of a name.
            let segment = segment.trim_start_matches(is_html_whitespace);
            if segment.is_empty()
                || declaration_name(segment).is_some_and(|name| replaced.contains(&name))
            {
                continue;
            }
            // CSS closes what is open at the end of the attribute anyway, so
            // closing the last declaration keeps its meaning.
            if index + 1 == count && !closer.is_empty() {
                kept.push(format!("{segment}{closer}"));
            } else {
                kept.push(segment.to_owned());
            }
        }
        kept.join("; ")
    }
}

/// The properties whose declarations go when a property is set.
struct Replaced<'a> {
    property: Option<CowRcStr<'a>>,
    /// The longhands of the property, if it is a shorthand.
    longhands: &'static [PropertyId],
}

impl<'a> Replaced<'a> {
    fn by(property: &'a str) -> Self {
        // Read as CSS reads it, like the names it is compared with.
        let property = declaration_name(property);
        let shorthand = Shorthand::from_name(property.as_deref().unwrap_or(""));
        Self {
            property,
            longhands: shorthand.map_or(&[], |shorthand| shorthand.longhands()),
        }
    }

    fn contains(&self, name: &str) -> bool {
        let property = self.property.as_deref().unwrap_or("");
        // The names of custom properties are case-sensitive.
        if property.starts_with("--") || name.starts_with("--") {
            return name == property;
        }
        name.eq_ignore_ascii_case(property)
            || self
                .longhands
                .iter()
                .any(|longhand| name.eq_ignore_ascii_case(longhand.name()))
            || Shorthand::from_name(name).is_some_and(|part| {
                part.longhands()
                    .iter()
                    .all(|longhand| self.longhands.contains(longhand))
            })
    }
}

/// Why a declaration set from Rust is refused.
fn refusal(message: String) -> Diagnostic {
    Diagnostic {
        location: Location::START,
        message,
    }
}

/// Checks that `declaration` is exactly one valid declaration.
fn check_declaration(declaration: &str) -> Result<(), Diagnostic> {
    require_one_declaration(declaration).map_err(refusal)?;
    let (block, diagnostics) = parse_declarations(declaration, Location::START);
    if let Some(diagnostic) = diagnostics.into_iter().next() {
        return Err(diagnostic);
    }
    if block.declarations.is_empty() {
        return Err(refusal(format!("`{declaration}` declares nothing")));
    }
    Ok(())
}

/// The name a declaration starts with, as CSS reads it: after white space
/// and comments, with its escapes decoded.
fn declaration_name(declaration: &str) -> Option<CowRcStr<'_>> {
    Parser::new(declaration).expect_ident_cloned().ok()
}

/// Checks that `declaration` is a single declaration that leaves nothing
/// open. The error is a message.
pub(crate) fn require_one_declaration(declaration: &str) -> Result<(), String> {
    let Segments { segments, closer } = declaration_segments(declaration);
    if segments.len() != 1 || !closer.is_empty() {
        return Err(format!(
            "`{declaration}` is not one declaration: a value holds no `;` and no unclosed \
             string, comment or bracket"
        ));
    }
    Ok(())
}

/// The declarations of a declaration list.
pub(crate) struct Segments<'t> {
    pub(crate) segments: Vec<&'t str>,
    /// The text that closes the escape, string, comment and brackets left
    /// open at the end. Empty if none is.
    pub(crate) closer: String,
}

/// Splits a declaration list at each `;` outside of strings, comments and
/// brackets.
pub(crate) fn declaration_segments(text: &str) -> Segments<'_> {
    let mut segments = Vec::new();
    let mut open = Open::default();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((index, char)) = chars.next() {
        let next = chars.peek().map(|&(_, next)| next);
        if open.comment {
            if char == '*' && next == Some('/') {
                chars.next();
                open.comment = false;
            }
            continue;
        }
        if char == '\\' {
            open.escape = chars.next().is_none();
            continue;
        }
        if let Some(quote) = open.quote {
            // A line break ends a string too, as an invalid one.
            if char == quote || matches!(char, '\n' | '\r' | '\x0C') {
                open.quote = None;
            }
            continue;
        }
        match char {
            '"' | '\'' => open.quote = Some(char),
            '/' if next == Some('*') => {
                chars.next();
                open.comment = true;
            }
            '(' => open.brackets.push(')'),
            '[' => open.brackets.push(']'),
            '{' => open.brackets.push('}'),
            ')' | ']' | '}' => {
                if open.brackets.last() == Some(&char) {
                    open.brackets.pop();
                }
            }
            ';' if open.brackets.is_empty() => {
                segments.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    if !text[start..].trim_matches(is_html_whitespace).is_empty() {
        segments.push(&text[start..]);
    }
    Segments {
        segments,
        closer: open.closer(),
    }
}

/// What is open at a place in a declaration list.
#[derive(Default)]
struct Open {
    /// The closing bracket of each open one, outermost first.
    brackets: Vec<char>,
    /// The quote that ends the open string.
    quote: Option<char>,
    comment: bool,
    /// Whether the text ends in a `\`, which would escape what is added
    /// after it.
    escape: bool,
}

impl Open {
    /// The text that closes everything open.
    fn closer(&self) -> String {
        let mut closer = String::new();
        if self.escape {
            // Before a line break, a `\` escapes nothing outside of a
            // string, and continues a string.
            closer.push('\n');
        }
        if self.comment {
            closer.push_str("*/");
        }
        closer.extend(self.quote);
        closer.extend(self.brackets.iter().rev());
        closer
    }
}
