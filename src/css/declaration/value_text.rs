//! Finds the text of a declaration's value.

use cssparser::{ParseError, Parser, Token};

/// The value of a declaration as written.
pub(super) struct ValueText<'i> {
    /// The text between the colon and `!important`, without surrounding
    /// whitespace.
    pub(super) text: &'i str,
    /// The byte offset where `text` ends.
    pub(super) end: u32,
    /// Whether `!important` follows the text.
    pub(super) important: bool,
    /// Whether the text uses `var()`.
    pub(super) variables: bool,
}

impl<'i> ValueText<'i> {
    /// Reads a declaration's value to its end.
    ///
    /// It fails on what no value may hold: a bad string or URL, a closing
    /// bracket without its opening one, or a `!` outside of brackets that does
    /// not start a final `!important`.
    pub(super) fn read(input: &mut Parser<'i>) -> Result<Self, ()> {
        input.skip_whitespace();
        let start = input.position();
        let mut end = start;
        let mut important = false;
        let mut variables = false;
        while let Ok(token) = input.next() {
            if matches!(token, Token::Delim('!')) {
                if input.expect_ident_matching("important").is_err() || !input.is_exhausted() {
                    return Err(());
                }
                important = true;
                break;
            }
            let token = token.clone();
            read_token(&token, input, &mut variables)?;
            end = input.position();
        }
        Ok(ValueText {
            text: input.slice(start..end),
            end: end.byte_index() as u32,
            important,
            variables,
        })
    }
}

/// Checks `token`, which `input` just returned, and the block it opens, if it
/// opens one. Inside of a block, `!` is allowed.
fn read_token(token: &Token, input: &mut Parser, variables: &mut bool) -> Result<(), ()> {
    match token {
        Token::Function(name) => *variables |= name.eq_ignore_ascii_case("var"),
        Token::ParenthesisBlock | Token::SquareBracketBlock | Token::CurlyBracketBlock => {}
        Token::BadString(_)
        | Token::BadUrl(_)
        | Token::CloseParenthesis
        | Token::CloseSquareBracket
        | Token::CloseCurlyBracket => return Err(()),
        _ => return Ok(()),
    }
    input
        .parse_nested_block(|input| {
            while let Ok(token) = input.next() {
                let token = token.clone();
                read_token(&token, input, variables).map_err(|()| ParseError::custom(()))?;
            }
            Ok::<_, ParseError<()>>(())
        })
        .map_err(|_| ())
}
