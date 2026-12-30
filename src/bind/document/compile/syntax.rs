//! The forms of `data-for` and `data-on-<event>`, which are more than one
//! expression.

use crate::{
    bind::{Expression, ExpressionError},
    limits::MAX_ACTION_ARGUMENTS,
};

/// The parts of `item : list` or `item, index : list`.
pub(super) struct Loop<'t> {
    pub(super) item: &'t str,
    pub(super) index: Option<&'t str>,
    pub(super) list: Expression,
}

/// Parses the value of a `data-for`.
pub(super) fn parse_loop(text: &str) -> Result<Loop<'_>, ExpressionError> {
    let malformed =
        || ExpressionError::new(0, "`data-for` is `item : list` or `item, index : list`");
    let (names, list) = text.split_once(':').ok_or_else(malformed)?;
    let (item, index) = match names.split_once(',') {
        Some((item, index)) => (item.trim(), Some(index.trim())),
        None => (names.trim(), None),
    };
    if !is_name(item) || index.is_some_and(|index| !is_name(index)) {
        return Err(malformed());
    }
    let list_start = names.len() + 1;
    let list = Expression::parse(list)
        .map_err(|error| ExpressionError::new(list_start + error.offset, error.message))?;
    Ok(Loop { item, index, list })
}

/// Whether an expression can read `name`.
fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !matches!(name, "true" | "false" | "null")
}

/// The parts of `name` or `name(expression, ...)`.
pub(super) struct Action<'t> {
    pub(super) name: &'t str,
    pub(super) arguments: Vec<Argument>,
}

pub(super) struct Argument {
    /// The byte offset of the argument in the action.
    pub(super) offset: usize,
    /// An error's offset is into the action too.
    pub(super) expression: Result<Expression, ExpressionError>,
}

/// Parses the value of a `data-on-<event>`. An argument that does not parse
/// does not make the action fail.
pub(super) fn parse_action(text: &str) -> Result<Action<'_>, ExpressionError> {
    let open = text.find('(');
    let name = text[..open.unwrap_or(text.len())].trim();
    if !is_action_name(name) {
        return Err(ExpressionError::new(
            0,
            "an action is a name, then its arguments in parentheses",
        ));
    }
    let arguments = match open {
        Some(open) => parse_arguments(text, open + 1)?,
        None => Vec::new(),
    };
    Ok(Action { name, arguments })
}

fn is_action_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

/// Parses the arguments of the action `text`, which start at `start`, after
/// the opening parenthesis.
fn parse_arguments(text: &str, start: usize) -> Result<Vec<Argument>, ExpressionError> {
    let Some(end) = text.rfind(')').filter(|&end| end >= start) else {
        return Err(ExpressionError::new(text.len(), "`)` is missing"));
    };
    if !text[end + 1..].trim().is_empty() {
        return Err(ExpressionError::new(
            end + 1,
            "nothing may follow the arguments",
        ));
    }
    let list = &text[start..end];
    if list.trim().is_empty() {
        return Ok(Vec::new());
    }
    let arguments = split_arguments(list);
    if arguments.len() > MAX_ACTION_ARGUMENTS {
        return Err(ExpressionError::new(
            start,
            format!("an action takes at most {MAX_ACTION_ARGUMENTS} arguments"),
        ));
    }
    let parse = |(offset, argument): (usize, &str)| {
        let offset = start + offset;
        let expression = Expression::parse(argument)
            .map_err(|error| ExpressionError::new(offset + error.offset, error.message));
        Argument { offset, expression }
    };
    Ok(arguments.into_iter().map(parse).collect())
}

/// Splits `list` at the commas outside of strings, parentheses and brackets.
/// Each argument comes with its byte offset.
fn split_arguments(list: &str) -> Vec<(usize, &str)> {
    let mut arguments = Vec::new();
    let mut start = 0;
    let mut depth = 0_usize;
    let mut quote = None;
    let mut chars = list.char_indices();
    while let Some((at, char)) = chars.next() {
        match quote {
            Some(_) if char == '\\' => {
                chars.next();
            }
            Some(open) if char == open => quote = None,
            Some(_) => {}
            None => match char {
                '"' | '\'' => quote = Some(char),
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    arguments.push((start, &list[start..at]));
                    start = at + 1;
                }
                _ => {}
            },
        }
    }
    arguments.push((start, &list[start..]));
    arguments
}
