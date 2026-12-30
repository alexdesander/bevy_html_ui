//! Bindings: expressions that read the game's data, and documents that show
//! it. `bevy_reflect` gives access to the data.
//!
//! # Expressions
//!
//! An [`Expression`] computes a [`Value`] from names. A [`Scope`] tells what
//! the names stand for, which usually is reflected data of the game.
//!
//! Literals are numbers (`12`, `0.5`, `1e3`), strings in `'...'` or `"..."`,
//! `true`, `false` and `null`. In a string, `\n` is a line break and `\t` a
//! tab. A backslash before any other character stands for that character.
//!
//! Paths look into data:
//!
//! - `name.field.sub` reads fields of structs, and `.0` those of tuples and
//!   tuple structs.
//! - `[index]` reads an entry of a list or an array by an integer, and one of
//!   a map by a string or an integer. An index past the end and a missing key
//!   give null.
//! - The fields of an enum are those of its active variant. A field that only
//!   another variant has is null.
//! - Any field or index of null is null. So `target.name` is null without a
//!   target, and no error.
//!
//! `t("id", name: value)` formats a message from the
//! [translator](crate::translation::Translator). The id can be any expression that
//! gives a string. The values of the arguments are
//! strings, booleans or numbers, and their names can be quoted, as in
//! `t("cart", "item-count": n)`.
//!
//! The operators, from the loosest to the tightest:
//!
//! | Operators | Meaning |
//! | --- | --- |
//! | `value \| name`, `value \| name(arguments)` | formatters, chained left to right |
//! | `c ? a : b` | `a` if `c` is truthy, else `b`; associates to the right |
//! | `\|\|` | or, short-circuit, gives a boolean |
//! | `&&` | and, short-circuit, gives a boolean |
//! | `==` `!=` | the same type and value, null equal only to null |
//! | `<` `<=` `>` `>=` | numbers with numbers, strings with strings |
//! | `+` `-` | arithmetic; `+` joins as text when either side is a string |
//! | `*` `/` `%` | arithmetic |
//! | `-` `!` | negation, not (prefix) |
//! | `.field` `[index]` | paths |
//!
//! So `a + b | format(1)` formats the sum. Arithmetic is in `f64`. An operator
//! on types that it does not apply to is an error of kind
//! [`EvalErrorKind::Type`], and so is comparing two pieces of reflected data
//! with `==`.
//!
//! Everything is truthy but `false`, null, 0, NaN, the empty string and an
//! empty list. [`Value::to_text`] gives the text of a value, and [`Number`]
//! describes how numbers show. [`Formatters`] lists the built-in formatters,
//! to which the game can add its own.
//!
//! # Templates
//!
//! A [`Template`] is text with `{{expression}}` parts. To render it, each part
//! is evaluated and the texts are joined.
//!
//! # Documents
//!
//! The body of a parsed [`Document`](crate::Document) can bind to named
//! [`Sources`]. [`Document::update_bindings`](crate::Document::update_bindings)
//! describes the markup for it: `{{expression}}` in texts and attributes, the
//! attributes `data-class-<name>`, `data-style-<property>`,
//! `data-attr-<name>` and `data-show`, and `data-if` and `data-for`.
//!
//! `data-value` and `data-checked` bind a form control both ways. The control
//! shows the data at their path, and each `input` event at it queues a
//! [`Write`] of its value. The game takes these with
//! [`Document::take_writes`](crate::Document::take_writes) and applies them to
//! the data with [`Write::apply`].
//!
//! # Errors and limits
//!
//! An expression that does not parse gives an [`ExpressionError`], which has
//! the byte offset of the token at fault. An evaluation that fails gives an
//! [`EvalError`]. The [`limits`](crate::limits) bound the length and the
//! nesting of expressions, the arguments of a formatter and the length of a
//! text. No input makes this module panic or recurse without bound, but a
//! formatter of the game can.
//!
//! # Files
//!
//! | File | What it holds |
//! | --- | --- |
//! | `value`, `number`, `owned_value` | the values that expressions compute with |
//! | `reflect` | reading reflected data |
//! | `expression` | parsing and evaluating expressions |
//! | `formatters` | the functions behind `\|` |
//! | `template` | text with `{{expression}}` parts |
//! | `document` | the bindings of a document |
//! | `write` | what two-way bindings write back |

mod document;
mod expression;
mod formatters;
mod number;
mod owned_value;
mod reflect;
mod template;
#[cfg(test)]
mod tests;
mod value;
mod write;

pub use document::Sources;
pub(crate) use document::{ActionEvent, ArgumentReports, Bindings};
pub use expression::{EvalError, EvalErrorKind, Expression, ExpressionError};
pub use formatters::Formatters;
pub use number::Number;
pub use owned_value::OwnedValue;
pub use template::Template;
pub(crate) use template::openings;
pub use value::{Scope, Value};
pub use write::{Write, WriteError, WriteErrorKind};
