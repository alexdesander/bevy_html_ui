//! Replacing the `var()`s in one value.
//!
//! [`parse_template`] splits the text into [`Piece`]s, and a [`Walk`] puts
//! them together again with the values that a lookup gives.

use std::{ops::Range, sync::Arc};

use cssparser::{Parser, SourcePosition, Token};
use smol_str::SmolStr;

use crate::{
    css::nested_or,
    limits::{MAX_CSS_NESTING, MAX_SUBSTITUTION_BYTES},
};

/// Why a substitution failed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::style) enum Invalid {
    /// A `var()` is malformed, or it names a property without a value and has
    /// no fallback.
    Missing,
    /// The result is longer than [`MAX_SUBSTITUTION_BYTES`].
    TooLong,
    /// The step budget of the styling pass is spent.
    Budget,
}

impl Invalid {
    /// What to report about the property `name`.
    ///
    /// It is none for a spent budget, which is reported once for the whole
    /// pass instead.
    pub(in crate::style) fn message(self, name: &str) -> Option<String> {
        match self {
            Invalid::Missing => Some(format!(
                "`{name}` uses `var()` of a custom property without a value and without a fallback, so it is invalid"
            )),
            Invalid::TooLong => Some(format!(
                "`var()` substitution makes `{name}` longer than {MAX_SUBSTITUTION_BYTES} bytes, so it is invalid"
            )),
            Invalid::Budget => None,
        }
    }
}

/// Replaces every `var()` in `text` with the value that `lookup` gives for
/// its property, or else with its fallback.
///
/// Also returns the number of bytes produced, even if the substitution
/// failed. An empty comment separates a substituted value from a neighbor
/// that would otherwise form one token with it.
pub(in crate::style) fn substitute(
    text: &str,
    lookup: &mut dyn FnMut(&str) -> Option<Arc<str>>,
) -> (Result<String, Invalid>, usize) {
    if !mentions_var(text) {
        return (Ok(text.to_owned()), text.len());
    }
    let pieces = match parse_template(text) {
        Ok(pieces) => pieces,
        Err(invalid) => return (Err(invalid), 0),
    };
    let mut walk = Walk::default();
    walk.run(&pieces, text, &mut |name| match lookup(name) {
        Some(value) => Found::Value(value),
        None => Found::Absent { fallback: true },
    });
    walk.finish()
}

/// Whether `text` may hold a `var()`: it holds `var(` in any case.
pub(super) fn mentions_var(text: &str) -> bool {
    text.as_bytes()
        .windows(4)
        .any(|window| window[..3].eq_ignore_ascii_case(b"var") && window[3] == b'(')
}

/// CSS whitespace.
pub(super) fn is_whitespace(char: char) -> bool {
    matches!(char, ' ' | '\t' | '\n' | '\r' | '\x0C')
}

/// What a lookup gives for the property of a `var()`.
pub(super) enum Found {
    Value(Arc<str>),
    /// There is no value. The fallback of the `var()` is taken if it has one
    /// and `fallback` is set. Otherwise the substitution fails.
    Absent {
        fallback: bool,
    },
    /// The property is not resolved yet: pause, and ask again later.
    Wait,
}

/// How far a substitution has got through its pieces.
#[derive(Default)]
pub(super) struct Walk {
    /// The index of the next piece.
    cursor: usize,
    /// The text produced so far, up to a failure.
    text: String,
    /// Whether the last piece ended at a substitution.
    boundary: bool,
    failed: Option<Invalid>,
}

impl Walk {
    /// Substitutes the pieces from the cursor on, and returns whether it got
    /// to the end.
    ///
    /// It stops at a `var()` for which `lookup` says to wait. The next run
    /// looks it up again. After a failure, the remaining `var()`s are still
    /// looked up and their fallbacks taken, but no text is produced.
    pub(super) fn run(
        &mut self,
        pieces: &[Piece],
        text: &str,
        lookup: &mut dyn FnMut(&str) -> Found,
    ) -> bool {
        while let Some(piece) = pieces.get(self.cursor) {
            self.cursor += 1;
            match piece {
                Piece::Text(range) => self.push(&text[range.clone()], false),
                Piece::FallbackEnd => self.boundary = true,
                Piece::Var {
                    name,
                    fallback,
                    end,
                } => match lookup(name) {
                    Found::Wait => {
                        self.cursor -= 1;
                        return false;
                    }
                    Found::Value(value) => {
                        self.push(&value, true);
                        self.cursor = *end;
                    }
                    Found::Absent { fallback: follow } if *fallback && follow => {
                        self.boundary = true;
                    }
                    Found::Absent { .. } => {
                        self.failed.get_or_insert(Invalid::Missing);
                        self.cursor = *end;
                    }
                },
            }
        }
        true
    }

    /// Appends `piece`, which is source text or a `substituted` value, unless
    /// the substitution failed.
    fn push(&mut self, piece: &str, substituted: bool) {
        if self.failed.is_some() {
            return;
        }
        if piece.is_empty() {
            self.boundary |= substituted;
            return;
        }
        if (substituted || self.boundary)
            && let (Some(before), Some(after)) = (self.text.chars().last(), piece.chars().next())
            && joins(before, after)
        {
            self.text.push_str("/**/");
        }
        self.text.push_str(piece);
        self.boundary = substituted;
        if self.text.len() > MAX_SUBSTITUTION_BYTES {
            self.failed = Some(Invalid::TooLong);
        }
    }

    /// The result, and the number of bytes produced.
    pub(super) fn finish(self) -> (Result<String, Invalid>, usize) {
        let produced = self.text.len();
        match self.failed {
            Some(invalid) => (Err(invalid), produced),
            None => (Ok(self.text), produced),
        }
    }
}

/// Whether `before` followed by `after` can read as one token where they were
/// two, such as `1` and `px`.
fn joins(before: char, after: char) -> bool {
    let word = |char: char| {
        char.is_alphanumeric() || matches!(char, '-' | '_' | '.' | '\\') || !char.is_ascii()
    };
    word(before) && (word(after) || matches!(after, '%' | '('))
}

/// A part of a value that is parsed for substitution.
///
/// The pieces are in source order. Those of a fallback follow its `var()` and
/// end with a [`Piece::FallbackEnd`].
pub(super) enum Piece {
    /// The source text in this range, copied as it is.
    Text(Range<usize>),
    Var {
        name: SmolStr,
        /// Whether a fallback follows.
        fallback: bool,
        /// The index of the piece after the fallback.
        end: usize,
    },
    FallbackEnd,
}

/// The pieces of `text`, or why it cannot hold valid `var()`s.
pub(super) fn parse_template(text: &str) -> Result<Vec<Piece>, Invalid> {
    let mut parser = Parser::new(text);
    parser.set_nested_block_limit(MAX_CSS_NESTING);
    let mut pieces = Vec::new();
    template_into(&mut parser, &mut pieces)?;
    Ok(pieces)
}

/// Parses the tokens of `input` into `pieces`, and returns where the input
/// ended.
fn template_into(input: &mut Parser, pieces: &mut Vec<Piece>) -> Result<SourcePosition, Invalid> {
    let mut start = input.position();
    loop {
        let before = input.position();
        let Ok(token) = input.next_including_whitespace_and_comments() else {
            break;
        };
        match token.clone() {
            Token::Function(name) if name.eq_ignore_ascii_case("var") => {
                text_piece(pieces, start, before);
                nested(input, |input| var(input, pieces))?;
                start = input.position();
            }
            Token::Function(_)
            | Token::ParenthesisBlock
            | Token::SquareBracketBlock
            | Token::CurlyBracketBlock => {
                text_piece(pieces, start, input.position());
                // The closing bracket is part of the text after the block.
                start = nested(input, |input| template_into(input, pieces))?;
            }
            _ => {}
        }
    }
    let end = input.position();
    text_piece(pieces, start, end);
    Ok(end)
}

/// Adds the text from `start` to `end` as a piece, unless it is empty.
fn text_piece(pieces: &mut Vec<Piece>, start: SourcePosition, end: SourcePosition) {
    if start != end {
        pieces.push(Piece::Text(start.byte_index()..end.byte_index()));
    }
}

/// Runs `parse` on the block whose opening token `input` just returned.
fn nested<'i, T>(
    input: &mut Parser<'i>,
    parse: impl FnOnce(&mut Parser<'i>) -> Result<T, Invalid>,
) -> Result<T, Invalid> {
    nested_or(input, parse, |_| Invalid::Missing)
}

/// Parses the arguments of a `var()`: the name of a custom property, then
/// optionally a comma and a fallback.
fn var(input: &mut Parser, pieces: &mut Vec<Piece>) -> Result<(), Invalid> {
    let name = input.expect_ident_cloned().map_err(|_| Invalid::Missing)?;
    if !name.starts_with("--") || name.len() < 3 {
        return Err(Invalid::Missing);
    }
    let fallback = !input.is_exhausted();
    let at = pieces.len();
    pieces.push(Piece::Var {
        name: SmolStr::new(&*name),
        fallback,
        end: at + 1,
    });
    if fallback {
        input.expect_comma().map_err(|_| Invalid::Missing)?;
        input.skip_whitespace();
        template_into(input, pieces)?;
        pieces.push(Piece::FallbackEnd);
        let after = pieces.len();
        if let Piece::Var { end, .. } = &mut pieces[at] {
            *end = after;
        }
    }
    Ok(())
}
