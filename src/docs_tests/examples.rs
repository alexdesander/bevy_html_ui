//! The examples of the README and the guide.

use super::*;
use crate::{
    Document, Formatters, Location, Value, Viewport,
    css::{SelectorList, Stylesheet},
    html,
    test_support::{TestFonts, sheet},
};

const README: &str = page!("README.md");
const BINDINGS: &str = page!("docs/guide/bindings.md");
const HEADLESS: &str = page!("docs/guide/headless.md");

/// The code blocks of `language` on `page`.
fn blocks<'a>(page: &'a str, language: &str) -> Vec<&'a str> {
    let open = format!("```{language}\n");
    page.split(&open)
        .skip(1)
        .map(|block| &block[..block.find("```").unwrap()])
        .collect()
}

/// The document of `source` with its bindings applied, laid out with Ahem.
/// Checks that nothing is reported.
fn bound(source: &str, sources: &Named, formatters: &Formatters) -> Document {
    let parsed = html::parse(source).unwrap();
    assert_eq!(parsed.warnings, Vec::new());
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes)
        .with_binding_locations(parsed.binding_locations);
    assert_eq!(document.update_bindings(sources, formatters), Vec::new());
    document.set_viewport(Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    });
    assert_eq!(document.update(&mut TestFonts::ahem().env()), Vec::new());
    document
}

#[test]
fn the_quick_start_and_examples_load_their_styles_and_font() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/assets");
    let quick_start = blocks(README, "html")[1];
    let mut documents = vec![("ui", quick_start.to_owned())];
    for (folder, file) in [
        ("inventory", "inventory.html"),
        ("dialogue", "dialogue.html"),
        ("settings", "settings.html"),
        ("garage", "screen.html"),
        ("garage", "plate.html"),
        ("ui", "menu.html"),
        ("ui", "hud.html"),
        ("ui", "world.html"),
        ("ui", "flight.html"),
    ] {
        let source = std::fs::read_to_string(assets.join(folder).join(file)).unwrap();
        documents.push((folder, source));
    }
    for (folder, source) in documents {
        let assets = assets.join(folder);
        let read = |file: &str| std::fs::read_to_string(assets.join(file)).unwrap();
        let parsed = html::parse(&source).unwrap();
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        let [style] = parsed.styles.as_slice() else {
            panic!("expected one stylesheet")
        };
        let css = match style {
            html::StyleSource::Link { href, .. } => read(href),
            html::StyleSource::Inline { css, .. } => css.clone(),
        };
        let (sheet, diagnostics) = Stylesheet::parse(&css, Location::START);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(
            sheet
                .rules
                .iter()
                .any(|rule| matches!(rule, crate::css::Rule::FontFace(face)
            if face.sources.iter().any(|file| assets.join(file).is_file())))
        );
    }
}

#[test]
fn the_readme_headless_document_shows_the_clock_it_is_bound_to() {
    let source = blocks(HEADLESS, "html")[0];
    assert!(HEADLESS.contains("(name == \"clock\").then_some(self)"));
    let mut sources = Named::default();
    sources.set(
        "clock",
        Clock {
            seconds: 3,
            ..Clock::default()
        },
    );
    let mut document = bound(source, &sources, &Formatters::new());
    let css = blocks(HEADLESS, "css")[0];
    assert!(Stylesheet::parse(css, Location::START).1.is_empty());
    document.set_sheets(vec![sheet(css)]);
    assert!(document.update(&mut TestFonts::ahem().env()).is_empty());
    let dom = document.dom();
    let seconds = dom.element_by_id("seconds").unwrap();
    assert_eq!(dom.text_content(seconds), "3");
    assert_eq!(document.style(seconds).unwrap().color, ACCENT);
    assert!(dom.has_class(dom.element_by_id("panel").unwrap(), "tick"));
}

/// The `Health` that the bindings guide shows.
#[derive(Reflect)]
struct Health {
    current: f32,
    max: f32,
    effects: Vec<String>,
}

#[test]
fn the_readme_binding_markup_binds_to_its_sources_without_a_diagnostic() {
    let markup = blocks(BINDINGS, "html")[1];
    let rust = blocks(BINDINGS, "rust")[0];
    assert!(rust.contains("struct Health { current: f32, max: f32, effects: Vec<String> }"));
    assert!(rust.contains(".component::<Health>(\"enemy\", enemy)"));
    let mut sources = Named::default();
    sources.set("clock", Clock::default());
    sources.set(
        "enemy",
        Health {
            current: 20.0,
            max: 100.0,
            effects: vec!["Slow".into(), "Burn".into()],
        },
    );
    let source = format!("<!DOCTYPE html>\n<html><head></head><body>\n{markup}</body></html>");
    let document = bound(&source, &sources, &Formatters::new());
    let dom = document.dom();
    let plate = dom.query_selector(dom.root(), &SelectorList::parse(".plate").unwrap());
    let plate = plate.unwrap();
    assert!(dom.has_class(plate, "low"));
    assert_eq!(dom.attribute(plate, "style"), None);
    let bar = dom.query_selector(plate, &SelectorList::parse(".bar").unwrap());
    assert_eq!(dom.attribute(bar.unwrap(), "style"), Some("width: 20%"));
    assert!(dom.text_content(plate).contains("20 / 100"));
    assert!(dom.text_content(plate).contains("2 effects"));
    let items = dom.query_selector_all(plate, &SelectorList::parse("li").unwrap());
    let items: Vec<_> = items.iter().map(|&item| dom.text_content(item)).collect();
    assert_eq!(items, ["1. Slow", "2. Burn"]);
}

#[test]
fn the_readme_formatter_formats_what_its_comment_shows() {
    let rust = blocks(BINDINGS, "rust")[1];
    // The formatter of the page, as written there.
    let mut formatters = Formatters::new();
    formatters.insert("percent", |arguments: &[Value]| match arguments {
        [Value::Number(value), Value::Number(max)] => Ok(Value::String(
            format!("{:.0} %", value.value() / max.value() * 100.0).into(),
        )),
        _ => Err("takes two numbers".into()),
    });
    assert!(
        rust.contains("formatters.insert(\"percent\", |arguments: &[Value]| match arguments {")
    );
    assert!(rust.contains("format!(\"{:.0} %\", value.value() / max.value() * 100.0)"));
    let comment = "{{enemy.current | percent(enemy.max)}}";
    assert!(rust.contains(comment));
    let mut sources = Named::default();
    sources.set(
        "enemy",
        Health {
            current: 20.0,
            max: 80.0,
            effects: Vec::new(),
        },
    );
    let source =
        format!("<!DOCTYPE html>\n<html><head></head><body><p>{comment}</p></body></html>");
    let document = bound(&source, &sources, &formatters);
    let dom = document.dom();
    assert_eq!(dom.text_content(dom.body().unwrap()), "25 %");
}
