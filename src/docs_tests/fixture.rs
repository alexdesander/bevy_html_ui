//! The fixture document `tests/fixtures/ui/hello.html`.

use super::*;
use crate::{
    Document, Formatters, Location, Viewport,
    css::{SelectorList, Stylesheet},
    html,
    test_support::{TestFonts, sheet},
};

const HELLO_HTML: &str = page!("tests/fixtures/ui/hello.html");
const HELLO_CSS: &str = page!("tests/fixtures/ui/hello.css");

/// The document with its sheet and its clock at 0, laid out and painted with
/// Ahem in a viewport of 800 by 600 px.
fn fixture_document() -> (Document, TestFonts) {
    let parsed = html::parse(HELLO_HTML).unwrap();
    let mut document = Document::new(parsed.dom).with_binding_locations(parsed.binding_locations);
    let mut sources = Named::default();
    sources.set("clock", Clock::default());
    assert_eq!(
        document.update_bindings(&sources, &Formatters::new()),
        Vec::new()
    );
    document.set_sheets(vec![sheet(HELLO_CSS)]);
    document.set_viewport(Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    });
    let mut fonts = TestFonts::ahem();
    assert_eq!(document.update(&mut fonts.env()), Vec::new());
    (document, fonts)
}

/// Whether `a` and `b` differ by at most 1/64 px, to which layout rounds.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0 / 64.0
}

#[test]
fn the_fixture_document_and_sheet_load_without_warnings() {
    let parsed = html::parse(HELLO_HTML).unwrap();
    assert_eq!(parsed.warnings, Vec::new());
    let (sheet, diagnostics) = Stylesheet::parse(HELLO_CSS, Location::START);
    assert_eq!(diagnostics, Vec::new());
    assert!(!sheet.rules.is_empty());
}

#[test]
fn the_fixture_document_links_its_sheet_and_binds_to_the_clock() {
    let parsed = html::parse(HELLO_HTML).unwrap();
    assert!(matches!(
        &parsed.styles[..],
        [html::StyleSource::Link { href, media: None, .. }] if href == "hello.css"
    ));
    let (document, _) = fixture_document();
    let dom = document.dom();
    let panel = dom.element_by_id("panel").unwrap();
    let seconds = dom.element_by_id("seconds").unwrap();
    assert!(dom.has_class(panel, "panel"));
    assert_eq!(dom.tag(seconds), Some("span"));
    assert_eq!(dom.text_content(seconds), "0");
    assert!(dom.descendants(panel).any(|node| node == seconds));
}

#[test]
fn the_fixture_document_lays_out_a_panel_with_a_heading_and_a_row_of_three_cards() {
    let (document, _) = fixture_document();
    let dom = document.dom();
    let panel = dom.element_by_id("panel").unwrap();
    // 560px wide, 24px padding and a 2px border, inside the body's 40px margin.
    let panel_box = document.border_box(panel).unwrap();
    assert_eq!(
        (panel_box.x, panel_box.y, panel_box.width),
        (40.0, 40.0, 612.0)
    );
    let style = document.style(panel).unwrap();
    assert_eq!(style.border_top_width, 2.0);
    assert_ne!(style.border_top_color, ACCENT);
    let seconds = dom.element_by_id("seconds").unwrap();
    assert_eq!(document.style(seconds).unwrap().color, ACCENT);

    let selectors = SelectorList::parse(".card").unwrap();
    let cards = dom.query_selector_all(dom.root(), &selectors);
    let boxes: Vec<_> = cards
        .iter()
        .map(|&card| document.border_box(card).unwrap())
        .collect();
    assert_eq!(boxes.len(), 3);
    // Side by side, the same width, with a 12px gap, filling the panel's content box.
    for pair in boxes.windows(2) {
        assert_eq!(pair[0].y, pair[1].y);
        assert!(near(pair[0].width, pair[1].width), "{boxes:?}");
        assert!(
            near(pair[0].x + pair[0].width + 12.0, pair[1].x),
            "{boxes:?}"
        );
    }
    assert!(near(boxes[0].x, 66.0), "{boxes:?}");
    assert!(near(boxes[2].x + boxes[2].width, 66.0 + 560.0), "{boxes:?}");
    let h1 = dom
        .query_selector(panel, &SelectorList::parse("h1").unwrap())
        .unwrap();
    assert_eq!(document.border_box(h1).unwrap().y, 66.0);
    assert!(boxes[0].y > document.border_box(h1).unwrap().y);
}

#[test]
fn the_fixture_bindings_restyle_the_panel_and_its_accent_card_and_replace_the_counter() {
    let (mut document, mut fonts) = fixture_document();
    let dom = document.dom();
    let panel = dom.element_by_id("panel").unwrap();
    let seconds = dom.element_by_id("seconds").unwrap();
    let accent = dom
        .query_selector(panel, &SelectorList::parse(".accent").unwrap())
        .unwrap();
    let signal = dom.element_by_id("signal").unwrap();
    let before = document.style(accent).unwrap().background_color;
    let mut sources = Named::default();
    sources.set(
        "clock",
        Clock {
            seconds: 1,
            fade: 0.25,
            log: vec!["second 1, odd".into(), "second 0, even".into()],
            ..Clock::default()
        },
    );
    let formatters = Formatters::new();
    assert_eq!(document.update_bindings(&sources, &formatters), Vec::new());
    assert_eq!(document.update(&mut fonts.env()), Vec::new());
    let dom = document.dom();
    assert_eq!(dom.text_content(seconds), "1");
    let entries = dom.query_selector_all(panel, &SelectorList::parse(".log > div").unwrap());
    let entries: Vec<_> = entries
        .iter()
        .map(|&entry| dom.text_content(entry))
        .collect();
    assert_eq!(entries, ["1. second 1, odd", "2. second 0, even"]);
    assert_eq!(document.style(signal).unwrap().rare.opacity, 0.25);
    assert_eq!(document.style(panel).unwrap().border_top_color, ACCENT);
    assert_eq!(document.style(accent).unwrap().background_color, ACCENT);

    sources.set(
        "clock",
        Clock {
            seconds: 2,
            ..Clock::default()
        },
    );
    document.update_bindings(&sources, &formatters);
    document.update(&mut fonts.env());
    assert_ne!(document.style(panel).unwrap().border_top_color, ACCENT);
    assert_eq!(document.style(accent).unwrap().background_color, before);
}
