//! The font that the targets lay out with.

use std::{cell::RefCell, sync::Arc};

use bevy_html_ui::{
    FontEnv,
    parley::{
        FontContext, LayoutContext,
        fontique::{Blob, Collection, CollectionOptions},
    },
    translation::LanguageFonts,
};

/// Ahem alone.
pub struct Fonts {
    fonts: FontContext,
    layout: LayoutContext<u32>,
    languages: LanguageFonts,
}

impl Fonts {
    /// `generation` counts the changes of the fonts, as documents see them.
    pub fn env(&mut self, generation: u64) -> FontEnv<'_> {
        FontEnv {
            fonts: &mut self.fonts,
            layout: &mut self.layout,
            generation,
            default_family: "",
            languages: &self.languages,
        }
    }
}

thread_local! {
    pub static FONTS: RefCell<Fonts> = RefCell::new({
        let mut fonts = FontContext {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: false,
            }),
            source_cache: Default::default(),
        };
        fonts
            .collection
            .register_fonts(Blob::new(Arc::new(font_test_data::AHEM)), None);
        Fonts {
            fonts,
            layout: LayoutContext::new(),
            languages: LanguageFonts::default(),
        }
    });
}
