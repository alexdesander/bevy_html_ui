//! Numbers and quoted text, as fixtures and `.input` files write them.

/// Reads a number that is neither infinite nor NaN.
pub(super) fn finite(text: &str) -> Option<f32> {
    text.parse().ok().filter(|number: &f32| number.is_finite())
}

/// Writes `number` in the shortest form that reads back as it, and `-0` as
/// `0`.
pub(super) fn number_text(number: f32) -> String {
    if number == 0.0 {
        "0".to_owned()
    } else {
        number.to_string()
    }
}

/// Undoes the escapes of `bevy_html_ui::dump::quote` in the text between
/// the quotes. `None` if the text is not what that function writes.
pub(super) fn unquote(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(char) = chars.next() {
        out.push(match char {
            '"' => return None,
            '\\' => match chars.next()? {
                '"' => '"',
                '\\' => '\\',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\x08',
                'f' => '\x0C',
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if hex.len() != 4 {
                        return None;
                    }
                    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
                }
                _ => return None,
            },
            char => char,
        });
    }
    Some(out)
}
