//! Splits the text of an expression into tokens.

use super::ExpressionError;

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Token {
    Number(f64),
    String(String),
    Name(String),
    /// An operator or punctuation.
    Symbol(&'static str),
    End,
}

impl Token {
    /// The token as messages name it.
    fn describe(&self) -> String {
        match self {
            Token::Number(_) => "a number".into(),
            Token::String(_) => "a string".into(),
            Token::Name(name) => format!("`{name}`"),
            Token::Symbol(symbol) => format!("`{symbol}`"),
            Token::End => "the end".into(),
        }
    }
}

/// All symbols. One that starts with another comes before it.
const SYMBOLS: [&str; 23] = [
    "&&", "||", "|", "==", "!=", "<=", ">=", "<", ">", "+", "-", "*", "/", "%", "!", "?", ":", "(",
    ")", "[", "]", ".", ",",
];

/// The tokens of a text, one at a time.
pub(super) struct Tokens<'s> {
    source: &'s str,
    /// The byte offset where the current token ends.
    end: usize,
    pub(super) current: Token,
    /// The byte offset where the current token starts.
    pub(super) start: usize,
}

impl<'s> Tokens<'s> {
    /// The tokens of `source`, at the first one.
    pub(super) fn new(source: &'s str) -> Result<Tokens<'s>, ExpressionError> {
        let mut tokens = Tokens {
            source,
            end: 0,
            current: Token::End,
            start: 0,
        };
        tokens.advance()?;
        Ok(tokens)
    }

    /// Goes to the next token.
    pub(super) fn advance(&mut self) -> Result<(), ExpressionError> {
        let after_dot = self.at(".");
        let rest = self.source[self.end..].trim_start();
        self.start = self.source.len() - rest.len();
        let (token, length) = match rest.as_bytes().first() {
            None => (Token::End, 0),
            // After a dot, digits are a field's name, so that `a.0.1` is two
            // steps and not a step by the number 0.1.
            Some(b'0'..=b'9') if after_dot => {
                let length = digits(rest.as_bytes());
                (Token::Name(rest[..length].to_owned()), length)
            }
            Some(b'0'..=b'9') => number(rest),
            Some(b'\'' | b'"') => string(rest)
                .ok_or_else(|| ExpressionError::new(self.start, "the string has no end"))?,
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_') => name(rest),
            Some(_) => symbol(rest).ok_or_else(|| {
                let char = rest.chars().next().unwrap_or_default();
                ExpressionError::new(self.start, format!("unexpected `{char}`"))
            })?,
        };
        self.current = token;
        self.end = self.start + length;
        Ok(())
    }

    /// Whether the current token is `symbol`.
    pub(super) fn at(&self, symbol: &str) -> bool {
        matches!(self.current, Token::Symbol(current) if current == symbol)
    }

    /// Goes past `symbol` if it is the current token, and returns whether it
    /// was.
    pub(super) fn eat(&mut self, symbol: &str) -> Result<bool, ExpressionError> {
        if !self.at(symbol) {
            return Ok(false);
        }
        self.advance()?;
        Ok(true)
    }

    /// Goes past `symbol`, which must be the current token.
    pub(super) fn expect(&mut self, symbol: &str) -> Result<(), ExpressionError> {
        if self.eat(symbol)? {
            Ok(())
        } else {
            Err(self.unexpected(&format!("`{symbol}`")))
        }
    }

    /// The error for a current token that is not what is `wanted` there.
    pub(super) fn unexpected(&self, wanted: &str) -> ExpressionError {
        ExpressionError::new(
            self.start,
            format!("expected {wanted}, found {}", self.current.describe()),
        )
    }
}

/// How many digits `bytes` starts with.
fn digits(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|b| b.is_ascii_digit()).count()
}

/// The number that `text` starts with, and its length: digits, then a
/// fraction and an exponent if they have digits too.
fn number(text: &str) -> (Token, usize) {
    let bytes = text.as_bytes();
    let mut length = digits(bytes);
    if bytes.get(length) == Some(&b'.') {
        let fraction = digits(&bytes[length + 1..]);
        if fraction > 0 {
            length += 1 + fraction;
        }
    }
    if matches!(bytes.get(length), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(length + 1), Some(b'+' | b'-')));
        let exponent = digits(&bytes[length + 1 + sign..]);
        if exponent > 0 {
            length += 1 + sign + exponent;
        }
    }
    // A number of this form always parses. A huge one is infinite.
    let number = text[..length].parse().unwrap_or(f64::INFINITY);
    (Token::Number(number), length)
}

/// The string literal that `text` starts with, and its length. `None` if it
/// is not closed.
fn string(text: &str) -> Option<(Token, usize)> {
    let mut chars = text.char_indices();
    let (_, quote) = chars.next()?;
    let mut content = String::new();
    loop {
        match chars.next()? {
            (index, char) if char == quote => return Some((Token::String(content), index + 1)),
            (_, '\\') => content.push(match chars.next()?.1 {
                'n' => '\n',
                't' => '\t',
                char => char,
            }),
            (_, char) => content.push(char),
        }
    }
}

/// The name that `text` starts with, and its length.
fn name(text: &str) -> (Token, usize) {
    let length = text
        .bytes()
        .take_while(|&b| b.is_ascii_alphanumeric() || b == b'_')
        .count();
    (Token::Name(text[..length].to_owned()), length)
}

/// The symbol that `text` starts with, and its length.
fn symbol(text: &str) -> Option<(Token, usize)> {
    let symbol = SYMBOLS.iter().find(|symbol| text.starts_with(**symbol))?;
    Some((Token::Symbol(symbol), symbol.len()))
}
