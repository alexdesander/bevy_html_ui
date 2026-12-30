//! CSS parses, matches and cascades without a panic, whatever it is.
//!
//! An input is CSS, as UTF-8 with invalid sequences replaced. It is read as a
//! declaration block and as a style sheet:
//!
//! - The diagnostics keep their limit, and their locations start at 1.
//! - Every typed value reads back from its serialization to the same
//!   serialization. That rounds numbers to six significant digits, as Chromium
//!   does.
//! - Every selector is matched against the elements of a small tree, and every
//!   media query is evaluated.
//! - Every easing function gives finite values.
//! - The sheet, and the input as a `style` attribute, are cascaded over the
//!   tree in two viewports. Every element gets a style, and each diagnostic
//!   names where it is from.
//!
//! To seed the corpus, from the repository root:
//!
//! ```sh
//! mkdir -p fuzz/corpus/ui_css
//! printf 'margin: 1px auto; color: rgba(1, 2, 3, .5) !important; --x: {a}; width: calc(50%% - 2em);\nfont: italic bold 12px/1.5 "A B", serif; border: thin solid hsl(120 50%% 50%%); flex: 1 0' > fuzz/corpus/ui_css/declarations.css
//! printf 'background: linear-gradient(to top left, red 1em 10%%, 30%%, currentcolor) right 1em top 5%% / 2em auto space no-repeat content-box, radial-gradient(circle closest-side at 10px, #0008, blue), red; background-size: cover, calc(1em + 5%%) 2vw; background-position-x: right calc(100%% + 1px)' > fuzz/corpus/ui_css/backgrounds.css
//! printf 'background: url(a.png) 5px / 2em round, url("b \\22 c.png") red; background-image: url( a.png ), none, URL(x\\20 y); image-rendering: crisp-edges; --u: url(u.png); background: var(--u); object-fit: scale-down; object-position: right calc(1em + 5%%) bottom 2px' > fuzz/corpus/ui_css/images.css
//! printf 'border-image: url(a.png) 30%% fill / 1em auto / 2 round space; border-image-slice: fill 1 2 3%% 4; border-image-width: calc(1em + 5%%) 0 auto; border-image-outset: 1.5 2px; border: 1px solid; box-shadow: inset 0 0 1em -2px red, 1px calc(2px + 1em) 3px currentcolor, #0008 5px 5px' > fuzz/corpus/ui_css/frames.css
//! printf 'transform: translate(10%%, calc(1em - 2px)) rotate(.2turn)scaleX(-2) skew(1rad, 5grad) matrix(1, 2, 3, 4, 5, 6); transform-origin: right 1em; --t: scale(1e39, 50%%); transform: var(--t); opacity: 1e39; opacity: -50%%' > fuzz/corpus/ui_css/transforms.css
//! printf '@import "a.css" screen;\n@font-face { font-family: A; src: url(a.ttf) }\n@media (min-width: 400px) and (max-height: 900px), print { ul > li:nth-child(2n+1):not(.x) { color: red } }\n:is(p, #m) ~ [data-k|=en i], div:first-of-type :empty + * { width: 1px }' > fuzz/corpus/ui_css/sheet.css
//! printf 'ul { overflow: auto } li::-webkit-scrollbar, ul::-webkit-scrollbar:hover { width: 1e30px; height: 5%%; display: none } ::-webkit-scrollbar-thumb:active:hover { background: red; min-height: 3em } ::-webkit-scrollbar-corner { color: var(--c) } ::-webkit-scrollbar-button { width: 1px } p::-webkit-scrollbar:vertical { width: 2px }' > fuzz/corpus/ui_css/scrollbars.css
//! printf 'html { overflow: auto } body::-webkit-scrollbar, html::-webkit-scrollbar:hover { width: 1e30px; display: none } body::-webkit-scrollbar-thumb:active { background: red } html::-webkit-scrollbar-corner { color: var(--c) } body { scrollbar-width: thin; overflow: scroll }' > fuzz/corpus/ui_css/viewport-bars.css
//! printf 'p::before { content: "a" "b\\a c"; display: block } li:after, *::after { content: normal; color: red } :is(p)::before { content: var(--t) } p { --t: "x" }' > fuzz/corpus/ui_css/pseudo.css
//! printf 'p { transition: opacity 1s steps(4, jump-none) -250ms, all 2s cubic-bezier(.1, 2, .3, -3) allow-discrete; animation: spin 1s linear(0, 0.5 25%% 75%%, 1) infinite alternate both paused, "b" auto; scroll-behavior: smooth; @starting-style { opacity: 0 } }\n@keyframes spin { from, 50%% { opacity: 0; animation-timing-function: step-start } to { transform: rotate(1turn); color: red !important } }\n@media (min-width: 400px) { @starting-style { li { top: 1px } } @-webkit-keyframes "b" { 10%% { --x: 1 } } }' > fuzz/corpus/ui_css/motion.css
//! ```

#![no_main]

use std::sync::{Arc, LazyLock};

use bevy_html_ui::{
    Diagnostic, Document, Dom, ImageBase, Location, NodeId, StyleOrigin, Viewport,
    css::{
        DeclarationBlock, Declared, PropertyId, PseudoElement, Rule, SelectorList, SheetEntry,
        Stylesheet, motion::Easing, parse_declarations, parse_value,
    },
    dump, html,
    limits::MAX_DIAGNOSTICS,
};
use libfuzzer_sys::fuzz_target;

/// The tree that every selector is matched against, and its elements.
static TREE: LazyLock<(Dom, Vec<NodeId>)> = LazyLock::new(|| {
    let source = "<!DOCTYPE html><html><head><title>t</title></head><body>\
        <div id=\"m\" class=\"a b\" data-k=\"en-US\"><p>one <span title=\"x y\">s</span></p><p class=\"x\"></p></div>\
        <ul><li>1</li><li class=\"x\">2</li><li>3</li></ul><section> </section><p>last<img src=\"a.png\" width=\"10\" height=\"20%\"></p>\
        <input placeholder=\"p\"><input type=\"checkbox\" checked disabled><input type=\"radio\" name=\"g\">\
        <select><option>o</option><option selected>p</option></select><progress></progress><label>l</label></body></html>";
    let dom = html::parse(source).unwrap().dom;
    let elements = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node).is_some())
        .collect();
    (dom, elements)
});

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
    scale: 1.0,
};

fn check_diagnostics(diagnostics: &[Diagnostic]) {
    assert!(diagnostics.len() <= MAX_DIAGNOSTICS);
    for diagnostic in diagnostics {
        assert!(diagnostic.location.line >= 1 && diagnostic.location.column >= 1);
    }
}

/// Matches the selectors of `rules` against the tree, evaluates their queries,
/// and checks their declarations and easing functions.
fn check_rules(rules: &[Rule]) {
    for rule in rules {
        match rule {
            Rule::Style(style) => {
                check_selectors(&style.selectors);
                check_declarations(&style.declarations);
            }
            Rule::Media(media) => {
                media.query.matches(&VIEWPORT);
                check_rules(&media.rules);
            }
            Rule::Import(import) => {
                import.query.matches(&VIEWPORT);
            }
            Rule::FontFace(face) => assert!(!face.sources.is_empty()),
            Rule::Keyframes(keyframes) => {
                for frame in &keyframes.frames {
                    assert!(
                        frame
                            .offsets
                            .iter()
                            .all(|offset| (0.0..=1.0).contains(offset))
                    );
                    if let Some(easing) = &frame.easing {
                        check_easing(easing);
                    }
                    check_declarations(&frame.declarations);
                }
            }
            Rule::StartingStyle(rules) => check_rules(rules),
        }
    }
}

/// Checks that a list matches an element of the tree exactly if one of its
/// selectors does, and that a query finds the same elements.
fn check_selectors(selectors: &SelectorList) {
    let (dom, elements) = &*TREE;
    let mut matched = Vec::new();
    for &element in elements {
        let best = selectors.matches(dom, element);
        let any = selectors
            .selectors()
            .iter()
            .any(|selector| selector.matches(dom, element));
        assert_eq!(best.is_some(), any);
        if any {
            matched.push(element);
        }
    }
    assert_eq!(dom.query_selector_all(dom.root(), selectors), matched);
}

/// Checks that `easing` gives finite values, also for a progress beyond 0 to 1.
fn check_easing(easing: &Easing) {
    for progress in [-1.5, -0.0, 0.0, 0.25, 0.5, 1.0 / 3.0, 0.999, 1.0, 2.5] {
        for before in [false, true] {
            let output = easing.at(progress, before);
            assert!(output.is_finite(), "{easing:?} at {progress}: {output}");
        }
    }
}

fuzz_target!(|bytes: &[u8]| {
    let source = String::from_utf8_lossy(bytes);
    let start = Location { line: 1, column: 1 };
    let (block, diagnostics) = parse_declarations(&source, start);
    check_diagnostics(&diagnostics);
    check_declarations(&block);

    let (sheet, diagnostics) = Stylesheet::parse(&source, start);
    check_diagnostics(&diagnostics);
    check_rules(&sheet.rules);
    cascade(sheet, &source);
});

/// Cascades `sheet`, and `source` as the `style` attribute of an element, over
/// the tree. Then dumps every computed value.
fn cascade(sheet: Stylesheet, source: &str) {
    let (dom, elements) = &*TREE;
    let mut document = Document::new(dom.clone());
    let _ = document
        .dom_mut()
        .set_attribute(elements[4], "style", source);
    document.set_sheets(vec![SheetEntry {
        sheet: Arc::new(sheet),
        conditions: Vec::new(),
        base: ImageBase::Document,
    }]);
    let small = Viewport {
        width: 300.0,
        height: 200.0,
        scale: 2.0,
    };
    for viewport in [VIEWPORT, small] {
        document.set_viewport(viewport);
        let diagnostics = document.update_styles();
        assert!(diagnostics.len() <= MAX_DIAGNOSTICS);
        for diagnostic in &diagnostics {
            check_diagnostics(std::slice::from_ref(&diagnostic.diagnostic));
            let known = match diagnostic.origin {
                StyleOrigin::Sheet(sheet) => sheet == 0,
                StyleOrigin::StyleAttribute(node) => node == elements[4],
                StyleOrigin::UserAgent | StyleOrigin::Document => true,
            };
            assert!(known, "{diagnostic:?}");
        }
        for &element in elements {
            let style = document.style(element).unwrap();
            for spec in style.rare.transitions.iter() {
                check_easing(&spec.easing);
            }
            for spec in style.rare.animations.iter() {
                check_easing(&spec.easing);
            }
        }
    }
    let parts = [None].into_iter().chain(PseudoElement::ALL.map(Some));
    let properties: Vec<_> = parts
        .flat_map(|part| {
            PropertyId::LONGHANDS
                .iter()
                .map(move |property| (part, property.clone()))
        })
        .collect();
    dump::styles(&document, &properties);
}

/// Checks that every typed value reads back from its serialization.
fn check_declarations(block: &DeclarationBlock) {
    for declaration in &block.declarations {
        let Declared::Value(value) = &declaration.value else {
            continue;
        };
        let css = value.to_css();
        let again = parse_value(&declaration.property, &css).unwrap_or_else(|error| {
            panic!(
                "{}: {css} does not read back: {error}",
                declaration.property.name()
            )
        });
        assert_eq!(again.to_css(), css, "{}", declaration.property.name());
    }
}
