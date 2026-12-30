//! The pseudo-language: the source language with accents and longer texts. It
//! shows which texts are not translated, and where a longer text does not fit.

use std::borrow::Cow;

/// Reserved language tag for the generated pseudo-language.
pub const PSEUDO: &str = "en-XA";

/// Gives the letters of `text` accents and makes it about a third longer.
pub(super) fn transform(text: &str) -> Cow<'_, str> {
    const LOWER: [char; 26] = [
        'á', 'ƀ', 'ç', 'ď', 'é', 'ƒ', 'ğ', 'ĥ', 'í', 'ĵ', 'ķ', 'ľ', 'ḿ', 'ñ', 'ó', 'ṕ', 'ɋ', 'ŕ',
        'š', 'ţ', 'ú', 'ṽ', 'ŵ', 'ẋ', 'ý', 'ž',
    ];
    const UPPER: [char; 26] = [
        'Á', 'Ƀ', 'Ç', 'Ď', 'É', 'Ƒ', 'Ğ', 'Ĥ', 'Í', 'Ĵ', 'Ķ', 'Ľ', 'Ḿ', 'Ñ', 'Ó', 'Ṕ', 'Ɋ', 'Ŕ',
        'Š', 'Ţ', 'Ú', 'Ṽ', 'Ŵ', 'Ẋ', 'Ý', 'Ž',
    ];
    let mut result = String::with_capacity(text.len());
    let mut count = 0usize;
    for ch in text.chars() {
        count += 1;
        result.push(match ch {
            'a'..='z' => LOWER[ch as usize - 'a' as usize],
            'A'..='Z' => UPPER[ch as usize - 'A' as usize],
            _ => ch,
        });
    }
    result.extend(std::iter::repeat_n('~', (count * 7).div_ceil(20)));
    Cow::Owned(result)
}
