//! The documents of 1,000 elements.

use bevy_reflect::PartialReflect;

use super::VIEWPORT;
use crate::{
    Document, Formatters, Sources,
    css::Stylesheet,
    html,
    test_support::{TestFonts, sheet},
};

/// The stylesheet and the body of a document of 1,000 elements without text.
///
/// They are sections of nested blocks and flex rows. Most of them have a
/// background or a border.
pub(crate) fn box_benchmark() -> (String, String) {
    let mut body = String::new();
    // 18 elements a section.
    for section in 0..56 {
        body.push_str(&format!(
            "<section class=\"s{}\"><div class=\"row\"><div></div><div class=\"grow\"></div><div></div></div>\
             <div class=\"box\"><div class=\"box\"><div class=\"box\"></div></div></div>\
             <div class=\"row wrap\"><div></div><div></div><div class=\"grow\"></div><div></div><div></div></div>\
             <div class=\"abs\"></div><div class=\"col\"><div></div><div></div></div></section>",
            section % 5
        ));
    }
    let css = ".row { display: flex; gap: 4px } .wrap { flex-wrap: wrap } .row > div { width: 120px; height: 20px } \
               .grow { flex: 1 } .box { padding: 3px; margin: 5px 0; border: 1px solid } \
               section { position: relative; padding: 2px } .abs { position: absolute; right: 0; top: 0; width: 10%; height: 10px } \
               .col { display: flex; flex-direction: column; width: 50% } .col > div { height: 7px } \
               section { background: #202830 } .row > div { background: #36c; border-radius: 4px } \
               .abs { background: #c33 } .col > div { background: rgba(255, 255, 255, 0.5) }";
    (css.to_owned(), body)
}

/// The stylesheet and the body of a document of about 1,000 elements with text
/// in the font Ahem.
///
/// The body has 300 short paragraphs, and 100 flex rows with a label and a
/// value. Most of them have a background. The first text of paragraph 200 is
/// bound to the source `line`, see [`Line`].
///
/// The sheet has 200 rules, like the theme of a game. Some style all elements
/// of a kind, many style one class or id, and some match only while an element
/// is hovered.
pub(super) fn text_benchmark() -> (String, String) {
    let mut body = String::new();
    for index in 0..300 {
        let first = if index == 200 {
            "{{line}}".to_owned()
        } else {
            format!("Paragraph {index} has ")
        };
        body.push_str(&format!(
            "<p class=\"c{}\">{first}<b>a few</b> short words in it.</p>",
            index % 38
        ));
        if index % 3 == 0 {
            body.push_str(&format!(
                "<div class=\"row r{}\" id=\"row{index}\"><span>Label {index}</span>\
                 <span class=\"value\">value {index}</span><i>x</i></div>",
                index / 3 % 38
            ));
        }
    }
    let mut css = String::from(
        "body { font: 14px/1.4 Ahem } p { margin: 4px 0 } .row { display: flex; gap: 8px }\n\
         .value { flex: 1; text-align: right } i { display: inline-block; width: 12px }\n\
         p { background: #eee } b { background: #fd0 } .row { background: #ddd }\n\
         .value { background: #fff; border-radius: 3px } i { background: #36c }\n",
    );
    // 5 kinds of 38 rules each.
    for n in 0..38 {
        css.push_str(&format!(
            ".c{n} {{ color: rgb({}, {}, 40) }}\n\
             .row.r{n} > span:first-child {{ padding: 0 {}px; border-left: 2px solid #{:03x} }}\n\
             p.c{n} b {{ border-bottom: 1px solid rgb(0, {}, 0) }}\n\
             #row{} .value {{ font-weight: bold; color: #333 }}\n\
             .panel .c{n}:hover, nav a.link{n} {{ background: #{:03x}; margin: 0 1em }}\n",
            n * 6,
            255 - n * 6,
            n % 4,
            n * 100,
            n * 6,
            n * 24,
            n * 50 + 7
        ));
    }
    (css, body)
}

/// The source `line` of [`text_benchmark`]: one of two texts.
pub(super) struct Line {
    pub(super) text: String,
    revision: u64,
}

impl Line {
    pub(super) fn new() -> Line {
        Line {
            text: "Paragraph 200 has ".to_owned(),
            revision: 1,
        }
    }

    /// Switches to the other text.
    pub(super) fn change(&mut self) {
        self.revision += 1;
        self.text = if self.revision.is_multiple_of(2) {
            "Paragraph 200 now holds "
        } else {
            "Paragraph 200 has "
        }
        .to_owned();
    }
}

impl Sources for Line {
    fn revision(&self, name: &str) -> Option<u64> {
        (name == "line").then_some(self.revision)
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        (name == "line").then_some(&self.text as &dyn PartialReflect)
    }
}

/// The HTML file with `body`.
pub(super) fn page(body: &str) -> String {
    format!("<!DOCTYPE html>\n<html><head></head><body>{body}</body></html>")
}

/// The document of the HTML file `source` with the sheet `css`, before its
/// first update.
pub(super) fn new_document(source: &str, css: &str) -> Document {
    let parsed = html::parse(source).unwrap();
    let document = Document::new(parsed.dom).with_binding_locations(parsed.binding_locations);
    with_sheet(document, css)
}

/// [`new_document`] without its bindings, which stay plain text.
pub(super) fn unbound_document(source: &str, css: &str) -> Document {
    with_sheet(Document::new(html::parse(source).unwrap().dom), css)
}

fn with_sheet(mut document: Document, css: &str) -> Document {
    let (_, diagnostics) = Stylesheet::parse(css, crate::Location::START);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    document.set_sheets(vec![sheet(css)]);
    document.set_viewport(VIEWPORT);
    document
}

/// [`new_document`] with its text bound to a new [`Line`], updated once.
pub(super) fn updated_document(source: &str, css: &str, fonts: &mut TestFonts) -> Document {
    let mut document = new_document(source, css);
    let diagnostics = document.update_bindings(&Line::new(), &Formatters::new());
    assert_eq!(diagnostics, Vec::new());
    assert_eq!(document.update(&mut fonts.env()), Vec::new());
    document
}
