//! The key of a shaped text.

use smol_str::SmolStr;

use crate::{
    FontEnv,
    css::values::{self, FamilyName},
    style::ComputedStyle,
};

/// What the text of an inline root was shaped from. Two roots with equal keys
/// shape to the same glyphs.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub(in crate::layout) struct ShapeKey {
    /// The generation of the fonts, that of the language settings (the active
    /// language and all family lists), and the default family.
    fonts: (u64, u64, SmolStr),
    words: Vec<u32>,
    /// All texts of the key, one after the other. Their lengths are in
    /// `words`.
    text: String,
}

impl ShapeKey {
    /// A key without content for text shaped with `fonts`. It has room for
    /// that of a short label.
    pub(in crate::layout) fn for_root(fonts: &FontEnv) -> Self {
        Self {
            fonts: (
                fonts.generation,
                fonts.languages.generation(),
                fonts.default_family.into(),
            ),
            words: Vec::with_capacity(16),
            text: String::with_capacity(16),
        }
    }

    pub(in crate::layout) fn digest(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }

    /// Whether the content is small enough for its shaped text to be kept as a
    /// recent one. See [`InlineLayout::reuse_text`].
    ///
    /// [`InlineLayout::reuse_text`]: crate::layout::InlineLayout::reuse_text
    pub(in crate::layout) fn short(&self) -> bool {
        self.words.len() <= 32 && self.text.len() <= 64
    }

    /// Adds a number.
    pub(in crate::layout) fn word(&mut self, word: u32) {
        self.words.push(word);
    }

    /// Adds a text.
    pub(in crate::layout) fn text(&mut self, text: &str) {
        self.words.push(text.len() as u32);
        self.text.push_str(text);
    }

    fn float(&mut self, value: f32) {
        self.word(value.to_bits());
    }

    /// Adds the fields of `style` that [`text_style`](super::text_style)
    /// reads. The color is not among them: it does not change the glyphs.
    pub(in crate::layout) fn style(&mut self, style: &ComputedStyle) {
        self.text(style.lang.as_ref().map_or("", |id| id.as_str()));
        self.word(style.font_family.0.len() as u32);
        for family in style.font_family.0.iter() {
            // The first word tells names from generic families: the length of
            // a name could equal the number of a generic family.
            match family {
                FamilyName::Named(name) => {
                    self.word(0);
                    self.text(name);
                }
                FamilyName::Generic(generic) => self.word(1 + *generic as u32),
            }
        }
        for value in [
            style.font_size,
            style.font_weight,
            style.font_stretch,
            style.letter_spacing,
            style.word_spacing,
        ] {
            self.float(value);
        }
        match &style.line_height {
            values::LineHeight::Normal => self.word(0),
            values::LineHeight::Number(number) => {
                self.word(1);
                self.float(*number);
            }
            values::LineHeight::Length(length) => {
                self.word(2);
                let px = match length {
                    values::LengthPercentage::Length(values::Length::Px(px)) => *px,
                    _ => 0.0,
                };
                self.float(px);
            }
        }
        self.word(style.font_style as u32);
        self.word(style.vertical_align as u32);
        self.word(style.white_space as u32);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::css::values::{FontFamily, GenericFamily};

    #[test]
    fn font_families_in_another_order_give_another_key() {
        // `Ahem` is as long as `fantasy`'s number.
        let key = |families: [FamilyName; 2]| {
            let mut style = ComputedStyle::initial().clone();
            style.font_family = FontFamily(Arc::new(families));
            let mut key = ShapeKey::default();
            key.style(&style);
            key
        };
        let (named, generic) = (
            FamilyName::Named("Ahem".into()),
            FamilyName::Generic(GenericFamily::Fantasy),
        );
        assert_ne!(key([named.clone(), generic.clone()]), key([generic, named]));
    }

    #[test]
    fn a_long_default_family_leaves_a_label_short() {
        let mut fonts = crate::test_support::TestFonts::ahem();
        let mut env = fonts.env();
        env.default_family = "A Default Family With A Name Far Longer Than Most";
        let key = |env: &FontEnv| {
            let mut key = ShapeKey::for_root(env);
            key.style(ComputedStyle::initial());
            key.text(&"x".repeat(60));
            key
        };
        let long = key(&env);
        assert!(long.short());
        env.default_family = "";
        assert_ne!(key(&env), long);
    }
}
