//! The font that cases are laid out with.

use std::sync::Arc;

use bevy_html_ui::{
    FontEnv,
    parley::{
        FontContext, LayoutContext,
        fontique::{Blob, Collection, CollectionOptions},
    },
    translation::LanguageFonts,
};

/// Ahem alone, as the family `Ahem`. Its glyphs are squares of known size.
///
/// A case loads it with `@font-face { font-family: Ahem; src: url(ahem.ttf); }`.
pub struct AhemFonts {
    fonts: FontContext,
    layout: LayoutContext<u32>,
    languages: LanguageFonts,
}

impl AhemFonts {
    pub fn new() -> AhemFonts {
        let mut fonts = FontContext {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: false,
            }),
            source_cache: Default::default(),
        };
        let registered = fonts
            .collection
            .register_fonts(Blob::new(Arc::new(font_test_data::AHEM)), None);
        let family = registered.first().map(|(id, _)| *id);
        assert_eq!(
            family.and_then(|id| fonts.collection.family_name(id)),
            Some("Ahem")
        );
        AhemFonts {
            fonts,
            layout: LayoutContext::new(),
            languages: LanguageFonts::default(),
        }
    }

    pub fn env(&mut self) -> FontEnv<'_> {
        FontEnv {
            fonts: &mut self.fonts,
            layout: &mut self.layout,
            generation: 1,
            default_family: "",
            languages: &self.languages,
        }
    }
}
