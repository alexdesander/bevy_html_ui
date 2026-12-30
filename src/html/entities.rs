//! Character references: `&amp;`, `&#65;` and `&#x41;`.

/// A character reference that was read.
pub(super) struct Reference {
    pub(super) char: char,
    /// The length in the source, in bytes. All of it is ASCII.
    pub(super) length: usize,
}

/// Reads the character reference at the start of `text`, whose first
/// character is a `&`.
///
/// A `&` stands for itself if no letter, digit or `#` follows it.
///
/// # Errors
/// The message, if the reference is not complete or names no character that
/// is allowed. A browser would repair these.
pub(super) fn read_reference(text: &str) -> Result<Reference, String> {
    let rest = &text[1..];
    if let Some(number) = rest.strip_prefix('#') {
        return read_numeric(number);
    }
    let length = leading(rest, |char| char.is_ascii_alphanumeric());
    if length == 0 {
        return Ok(Reference {
            char: '&',
            length: 1,
        });
    }
    let name = &rest[..length];
    if !rest[length..].starts_with(';') {
        return Err(format!(
            "`&{name}` is not a character reference: end it with `;`, or write `&amp;` for a `&`"
        ));
    }
    match NAMED.iter().find(|(known, _)| *known == name) {
        Some(&(_, char)) => Ok(Reference {
            char,
            length: "&;".len() + length,
        }),
        None => Err(format!(
            "unknown character reference `&{name};`: use a numeric one such as `&#x2014;`"
        )),
    }
}

/// Reads a numeric reference. `text` starts after its `&#`.
fn read_numeric(text: &str) -> Result<Reference, String> {
    let (digits, radix) = match text.strip_prefix(['x', 'X']) {
        Some(digits) => (digits, 16),
        None => (text, 10),
    };
    let count = leading(digits, |char| char.is_digit(radix));
    if count == 0 {
        return Err("`&#` starts no character reference: write `&amp;#` for the text".to_owned());
    }
    if !digits[count..].starts_with(';') {
        return Err("the character reference lacks its `;`".to_owned());
    }
    let number = &text[..text.len() - digits.len() + count];
    // A number too large for a u32 is too large for a character as well.
    let value = u32::from_str_radix(&digits[..count], radix).unwrap_or(u32::MAX);
    let char = numbered_char(value)
        .map_err(|problem| format!("the character reference `&#{number};` {problem}"))?;
    Ok(Reference {
        char,
        length: "&#;".len() + number.len(),
    })
}

/// The character with the number `value`, or what is wrong with it.
fn numbered_char(value: u32) -> Result<char, &'static str> {
    let Some(char) = char::from_u32(value) else {
        return Err("is not a Unicode scalar value");
    };
    match value {
        0 => Err("names no character"),
        0x80..=0x9F => Err("is read as windows-1252 by browsers"),
        0x7F => Err("is a control character"),
        // The tab, the line feed and the form feed are allowed.
        ..0x20 if !matches!(value, 0x09 | 0x0A | 0x0C) => Err("is a control character"),
        // Noncharacters are this range and the last two of every 65,536.
        0xFDD0..=0xFDEF => Err("is a noncharacter"),
        _ if value & 0xFFFE == 0xFFFE => Err("is a noncharacter"),
        _ => Ok(char),
    }
}

/// How many bytes at the start of `text` belong to characters that `accept`
/// takes.
fn leading(text: &str, accept: impl Fn(char) -> bool) -> usize {
    text.find(|char| !accept(char)).unwrap_or(text.len())
}

/// The named character references that the parser accepts.
const NAMED: &[(&str, char)] = &[
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{A0}'),
    ("shy", '\u{AD}'),
    ("ensp", '\u{2002}'),
    ("emsp", '\u{2003}'),
    ("thinsp", '\u{2009}'),
    ("zwnj", '\u{200C}'),
    ("zwj", '\u{200D}'),
    ("lrm", '\u{200E}'),
    ("rlm", '\u{200F}'),
    ("copy", '©'),
    ("reg", '®'),
    ("trade", '™'),
    ("hellip", '…'),
    ("mdash", '—'),
    ("ndash", '–'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("sbquo", '‚'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("bdquo", '„'),
    ("laquo", '«'),
    ("raquo", '»'),
    ("lsaquo", '‹'),
    ("rsaquo", '›'),
    ("bull", '•'),
    ("middot", '·'),
    ("dagger", '†'),
    ("Dagger", '‡'),
    ("prime", '′'),
    ("Prime", '″'),
    ("permil", '‰'),
    ("times", '×'),
    ("divide", '÷'),
    ("minus", '−'),
    ("plusmn", '±'),
    ("le", '≤'),
    ("ge", '≥'),
    ("ne", '≠'),
    ("asymp", '≈'),
    ("infin", '∞'),
    ("deg", '°'),
    ("micro", 'µ'),
    ("para", '¶'),
    ("sect", '§'),
    ("not", '¬'),
    ("macr", '¯'),
    ("acute", '´'),
    ("cedil", '¸'),
    ("uml", '¨'),
    ("ordf", 'ª'),
    ("ordm", 'º'),
    ("sup1", '¹'),
    ("sup2", '²'),
    ("sup3", '³'),
    ("frac12", '½'),
    ("frac14", '¼'),
    ("frac34", '¾'),
    ("iexcl", '¡'),
    ("iquest", '¿'),
    ("euro", '€'),
    ("pound", '£'),
    ("yen", '¥'),
    ("cent", '¢'),
    ("curren", '¤'),
    ("larr", '←'),
    ("uarr", '↑'),
    ("rarr", '→'),
    ("darr", '↓'),
    ("harr", '↔'),
    ("hearts", '♥'),
    ("spades", '♠'),
    ("clubs", '♣'),
    ("diams", '♦'),
    ("starf", '★'),
    ("star", '☆'),
    ("check", '✓'),
    ("cross", '✗'),
];
