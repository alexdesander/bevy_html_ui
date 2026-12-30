//! Numbers as HTML reads them from attributes and as JavaScript prints them.

use crate::dom::is_html_whitespace;

/// Reads one of HTML's valid floating-point numbers. `None` if `text` is not
/// one, or if it is too large to be finite.
///
/// Rust reads more than HTML allows, such as `1.`, `+1` and `inf`, so the
/// form is checked first.
pub(crate) fn parse_number(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let mut at = usize::from(bytes.first() == Some(&b'-'));
    // Skips the digits at `at` and counts them.
    let digits = |at: &mut usize| {
        let start = *at;
        while bytes.get(*at).is_some_and(u8::is_ascii_digit) {
            *at += 1;
        }
        *at - start
    };
    let whole = digits(&mut at);
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        if digits(&mut at) == 0 {
            return None;
        }
    } else if whole == 0 {
        return None;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at += 1;
        if matches!(bytes.get(at), Some(b'-' | b'+')) {
            at += 1;
        }
        if digits(&mut at) == 0 {
            return None;
        }
    }
    if at != bytes.len() {
        return None;
    }
    text.parse::<f64>().ok().filter(|number| number.is_finite())
}

/// Reads a non-negative integer as HTML reads the `size` attribute: digits
/// after white space, whatever follows them.
pub(super) fn parse_non_negative(text: &str) -> Option<u64> {
    let text = text.trim_start_matches(is_html_whitespace);
    let text = text.strip_prefix('+').unwrap_or(text);
    let length = text.bytes().take_while(u8::is_ascii_digit).count();
    if length == 0 {
        return None;
    }
    Some(text[..length].parse::<u64>().unwrap_or(u64::MAX))
}

/// `number` as JavaScript prints it: in the shortest form that reads back as
/// the same number, with an exponent from 1e21 on and below 1e-6.
pub(crate) fn format_number(number: f64) -> String {
    if number == 0.0 {
        return "0".to_owned();
    }
    let magnitude = number.abs();
    if (1e-6..1e21).contains(&magnitude) {
        return format!("{number}");
    }
    let text = format!("{number:e}");
    match text.split_once('e') {
        Some((mantissa, exponent)) if !exponent.starts_with('-') => {
            format!("{mantissa}e+{exponent}")
        }
        _ => text,
    }
}
