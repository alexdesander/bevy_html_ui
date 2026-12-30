//! The fonts that `lang` and the default family choose.

use super::{parallel::Threads, *};
use crate::test_support::TestFonts;

fn han_fonts() -> TestFonts {
    use crate::translation::{LanguageFonts, LanguageSpec};
    use parley::fontique::{Blob, FontInfoOverride, GenericFamily};

    let mut fonts = TestFonts::ahem();
    let collection = &mut fonts.fonts.collection;
    let cjk = include_bytes!("../../../tests/fixtures/fonts/NotoSansCJKjp-subset.otf");
    for family in ["Other", "Han"] {
        collection.register_fonts(
            Blob::new(std::sync::Arc::new(cjk)),
            Some(FontInfoOverride {
                family_name: Some(family),
                ..Default::default()
            }),
        );
    }
    let other = collection.family_id("Other").unwrap();
    collection.set_generic_families(GenericFamily::SansSerif, [other].into_iter());
    fonts.languages = LanguageFonts::new(&[
        LanguageSpec::new("zh-Hans", "Chinese").fonts("Missing, Han"),
        LanguageSpec::new("ja", "Japanese").fonts("Other"),
    ]);
    fonts.languages.set_active(Some("zh-Hans".parse().unwrap()));
    fonts
}

#[test]
fn lang_inherits_until_an_override_or_a_reset_to_the_active_language() {
    let mut fonts = han_fonts();
    let mut document = new_document(
        "body { font-family: Han }",
        "<div lang=ja><p>骨<span lang=zh-hans>骨</span><span lang=''>骨</span>\
         <span lang=bad!>骨</span></p></div><p>骨</p>",
        VIEWPORT,
    );
    let diagnostics = document.update(&mut fonts.env());
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].diagnostic.message.contains("lang"));
    assert!(diagnostics[0].diagnostic.message.contains("bad!"));
    let before = glyphs(&document);
    let (ja, zh) = (before[0], before[1]);
    assert_eq!(ja.0, zh.0);
    assert_ne!(ja.1, zh.1);
    assert_eq!(before, [ja, zh, zh, ja, zh]);
    fonts.languages.set_active(Some("ja".parse().unwrap()));
    assert!(document.update(&mut fonts.env()).is_empty());
    assert_eq!(glyphs(&document), [ja, zh, ja, ja, ja]);
}

#[test]
fn lang_changes_from_the_dom_and_bindings_only_reshape_their_subtrees() {
    use crate::{
        Formatters, Sources,
        test_support::{OneText, bound_source},
    };

    struct Choice(bool);
    impl Sources for Choice {
        fn revision(&self, _: &str) -> Option<u64> {
            Some(u64::from(self.0))
        }

        fn value(&self, _: &str) -> Option<&dyn bevy_reflect::PartialReflect> {
            Some(&self.0)
        }
    }

    let mut fonts = han_fonts();
    let mut document = bound_source(
        "<!DOCTYPE html><html><head></head><body>\
         <div id=d lang=ja><p id=t>{{t('label')}}</p></div>\
         <p><span data-attr-lang=\"pick ? 'ja' : 'zh-Hans'\">骨</span></p><p>骨</p>\
         </body></html>",
    );
    document.set_viewport(VIEWPORT);
    document.set_translator(Some(OneText::new("骨")));
    let formatters = Formatters::new();
    assert!(
        document
            .update_bindings(&Choice(false), &formatters)
            .is_empty()
    );
    assert!(document.update(&mut fonts.env()).is_empty());
    let t = document.dom().element_by_id("t").unwrap();
    assert_eq!(document.dom().text_content(t), "骨");
    let before = glyphs(&document);
    let (ja, zh) = (before[0], before[1]);
    assert_ne!(ja.0, zh.0);
    assert_ne!(ja.1, zh.1);
    assert_eq!(before, [ja, zh, zh]);
    let shaped = document.work().shaped;
    let d = document.dom().element_by_id("d").unwrap();
    document
        .dom_mut()
        .set_attribute(d, "lang", "zh-Hans")
        .unwrap();
    assert!(document.update(&mut fonts.env()).is_empty());
    assert_eq!(document.work().shaped - shaped, 1);
    assert_eq!(glyphs(&document), [zh, zh, zh]);
    assert!(
        document
            .update_bindings(&Choice(true), &formatters)
            .is_empty()
    );
    assert!(document.update(&mut fonts.env()).is_empty());
    assert_eq!(document.work().shaped - shaped, 2);
    assert_eq!(glyphs(&document), [zh, ja, zh]);
}

#[test]
fn lang_and_default_family_reach_shaping_workers_across_switches() {
    let mut fonts = han_fonts();
    let body = "<p>1骨骨骨骨骨<span lang=ja>骨</span></p>".repeat(40);
    let mut serial = new_document("", &body, VIEWPORT);
    let mut parallel = new_document("", &body, VIEWPORT);
    let pool = Threads::new(2);
    parallel.set_parallel(Some(pool.clone()));
    for tag in ["zh-Hans", "ja"] {
        fonts.languages.set_active(Some(tag.parse().unwrap()));
        let mut env = fonts.env();
        env.default_family = "Ahem";
        assert!(serial.update(&mut env).is_empty());
        assert!(parallel.update(&mut env).is_empty());
        assert_eq!(glyphs(&serial), glyphs(&parallel));
    }
    assert_eq!(pool.calls(), 2);
}

#[test]
fn lang_families_follow_named_and_default_families_and_precede_generics() {
    let mut fonts = han_fonts();
    let mut document = new_document(
        "body { font-family: sans-serif }",
        "<p>1骨<span style='font-family: sans-serif, Han'>1</span>\
         <span lang=en>骨</span><span style='font-family: Other'>骨</span></p>\
         <select id=field><option>1111</option></select>",
        VIEWPORT,
    );
    let mut env = fonts.env();
    env.default_family = "Ahem";
    assert!(document.update(&mut env).is_empty());
    let before = glyphs(&document);
    let (ahem, han, other) = (before[0].0, before[1].0, before[3].0);
    assert_ne!(ahem, han);
    assert_ne!(ahem, other);
    assert_ne!(han, other);
    assert_eq!(before[2].0, han);
    assert_eq!(before[4].0, other);
    let width = rect(&document, "field").unwrap()[2];
    env.default_family = "";
    assert!(document.update(&mut env).is_empty());
    assert_eq!(glyphs(&document)[0].0, han);
    assert!(rect(&document, "field").unwrap()[2] < width);
    let field = document.dom().element_by_id("field").unwrap();
    document
        .dom_mut()
        .set_attribute(field, "lang", "en")
        .unwrap();
    assert!(document.update(&mut env).is_empty());
    assert_eq!(rect(&document, "field").unwrap()[2], width);
}

#[test]
fn a_regional_lang_takes_its_parents_families() {
    let mut fonts = han_fonts();
    fonts.languages.set_active(Some("ja".parse().unwrap()));
    let mut document = new_document(
        "body { font-family: sans-serif }",
        "<p>骨</p><p lang=zh-Hans>骨</p><p lang=zh-Hans-CN>骨</p><p lang=ja-JP>骨</p>",
        VIEWPORT,
    );
    assert!(document.update(&mut fonts.env()).is_empty());
    let [ja, zh, zh_cn, ja_jp] = glyphs(&document)[..] else {
        panic!()
    };
    assert_ne!(ja.0, zh.0);
    assert_eq!([zh_cn, ja_jp], [zh, ja]);
}

#[test]
fn removed_invalid_and_moved_lang_take_the_new_inherited_language() {
    let mut fonts = han_fonts();
    let mut document = new_document(
        "body { font-family: Han }",
        "<div id=j lang=ja><p><span id=s lang=zh-Hans>骨</span></p><p id=m>骨</p></div>\
         <div id=z><p id=e>骨</p></div>",
        VIEWPORT,
    );
    assert!(document.update(&mut fonts.env()).is_empty());
    let before = glyphs(&document);
    let (zh, ja) = (before[0], before[1]);
    assert_ne!(zh, ja);
    assert_eq!(before, [zh, ja, zh]);
    let dom = document.dom();
    let [s, m, e, z] = ["s", "m", "e", "z"].map(|id| dom.element_by_id(id).unwrap());
    document.dom_mut().remove_attribute(s, "lang").unwrap();
    document.dom_mut().set_attribute(m, "lang", "bad!").unwrap();
    assert_eq!(document.update(&mut fonts.env()).len(), 1);
    assert_eq!(glyphs(&document), [ja, ja, zh]);
    document.dom_mut().append_child(z, m).unwrap();
    document.dom_mut().remove_attribute(m, "lang").unwrap();
    document.dom_mut().set_attribute(z, "lang", "JA").unwrap();
    document.dom_mut().set_attribute(e, "lang", "").unwrap();
    assert!(document.update(&mut fonts.env()).is_empty());
    assert_eq!(glyphs(&document), [ja, zh, ja]);
}

#[cfg(feature = "fluent")]
#[test]
fn lang_reaches_generated_content_and_text_fields_and_maps_the_pseudo_language() {
    use crate::translation::{LanguageFonts, LanguageSpec, Languages, PSEUDO};

    let mut fonts = han_fonts();
    let declared = Languages::new(LanguageSpec::new("zh-Hans", "Chinese").fonts("Han"))
        .language(LanguageSpec::new("ja", "Japanese").fonts("Other"))
        .pseudo(true);
    fonts.languages = LanguageFonts::from_languages(&declared);
    fonts.languages.set_active(Some("ja".parse().unwrap()));
    let mut document = new_document(
        "p::before { content: '骨' } input { font: 16px Han; width: 100px }",
        &format!(
            "<p></p><p lang={PSEUDO}></p>\
             <input lang=zh-Hans value=骨><input value=骨>"
        ),
        VIEWPORT,
    );
    assert!(document.update(&mut fonts.env()).is_empty());
    let shaped = glyphs(&document);
    assert_eq!(shaped.len(), 4, "{shaped:?}");
    let (ja, zh) = (shaped[0], shaped[1]);
    // The pseudo-language shapes with the source's locale and families.
    assert_ne!(ja.0, zh.0);
    assert_ne!(ja.1, zh.1);
    assert_eq!(shaped[2].1, zh.1);
    assert_eq!(shaped[3].1, ja.1);
}
