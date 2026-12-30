//! Test support: the Ahem font, whose glyphs are 1 em squares, documents
//! built from a sheet and a body, a random generator, and a log collector.

#[cfg(feature = "plugin")]
pub(crate) mod log;

use std::{
    cell::RefCell,
    sync::{Arc, Mutex},
};

use parley::{
    FontContext, LayoutContext,
    fontique::{Blob, Collection, CollectionOptions},
};

use crate::{
    Document, FontEnv, Location, StyleDiagnostic, Viewport,
    css::{SheetEntry, Stylesheet},
    html,
    translation::{ArgValue, Args, TranslateError, Translator},
};

/// The author sheet of `css`, whatever the parser says about it.
pub(crate) fn sheet(css: &str) -> SheetEntry {
    SheetEntry {
        sheet: Arc::new(Stylesheet::parse(css, Location::START).0),
        conditions: Vec::new(),
        base: crate::ImageBase::Document,
    }
}

/// A document whose body holds `body`, with the author sheet `css`, in
/// `viewport`, before its first update.
pub(crate) fn new_document(css: &str, body: &str, viewport: Viewport) -> Document {
    let source = format!("<!DOCTYPE html>\n<html><head></head><body>{body}</body></html>");
    let mut document = Document::new(html::parse(&source).unwrap().dom);
    document.set_sheets(vec![sheet(css)]);
    document.set_viewport(viewport);
    document
}

/// The document of the HTML `source` with its bindings.
pub(crate) fn bound_source(source: &str) -> Document {
    let parsed = html::parse(source).unwrap();
    Document::with_style_locations(parsed.dom, parsed.style_attributes)
        .with_image_locations(parsed.image_sources)
        .with_binding_locations(parsed.binding_locations)
}

/// Gives every message the same text, followed by the values of its arguments.
/// Fails for the message `missing`.
pub(crate) struct OneText(Mutex<(u64, String)>);

impl OneText {
    pub(crate) fn new(text: &str) -> Arc<OneText> {
        Arc::new(OneText(Mutex::new((0, text.into()))))
    }

    /// Changes the text, and the revision with it.
    pub(crate) fn set(&self, text: &str) {
        let mut current = self.0.lock().unwrap();
        *current = (current.0 + 1, text.into());
    }
}

impl Translator for OneText {
    fn revision(&self) -> u64 {
        self.0.lock().unwrap().0
    }

    fn translate(&self, id: &str, args: &Args) -> Result<String, TranslateError> {
        if id == "missing" {
            return Err(TranslateError::new("no text for `missing`"));
        }
        let mut text = self.0.lock().unwrap().1.clone();
        for (_, value) in args.iter() {
            match value {
                ArgValue::String(value) => text += value,
                ArgValue::Bool(value) => text += &value.to_string(),
                ArgValue::Int(value) => text += &value.to_string(),
                ArgValue::Float(value) => text += &value.to_string(),
            }
        }
        Ok(text)
    }
}

/// A deterministic xorshift64* generator.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) fn new(seed: u64) -> Random {
        Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// A number below `bound`, or 0 for a bound of 0.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % bound.max(1)
    }

    pub(crate) fn pick<'a>(&mut self, choices: &[&'a str]) -> &'a str {
        choices[self.below(choices.len())]
    }
}

/// A font context holding Ahem alone, and parley's scratch space.
pub(crate) struct TestFonts {
    pub(crate) fonts: FontContext,
    pub(crate) layout: LayoutContext<u32>,
    pub(crate) generation: u64,
    pub(crate) languages: crate::translation::LanguageFonts,
}

impl TestFonts {
    pub(crate) fn ahem() -> TestFonts {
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
        TestFonts {
            fonts,
            layout: LayoutContext::new(),
            generation: 1,
            languages: Default::default(),
        }
    }

    pub(crate) fn env(&mut self) -> FontEnv<'_> {
        FontEnv {
            fonts: &mut self.fonts,
            layout: &mut self.layout,
            generation: self.generation,
            default_family: "",
            languages: &self.languages,
        }
    }
}

thread_local! {
    static AHEM: RefCell<TestFonts> = RefCell::new(TestFonts::ahem());
}

/// Lays a document out, or lays it out and paints it, with Ahem.
pub(crate) trait LayOut {
    fn lay_out(&mut self) -> Vec<StyleDiagnostic>;
    fn paint(&mut self) -> Vec<StyleDiagnostic>;
}

impl LayOut for Document {
    fn lay_out(&mut self) -> Vec<StyleDiagnostic> {
        AHEM.with_borrow_mut(|fonts| self.update_layout(&mut fonts.env()))
    }

    fn paint(&mut self) -> Vec<StyleDiagnostic> {
        AHEM.with_borrow_mut(|fonts| self.update(&mut fonts.env()))
    }
}
