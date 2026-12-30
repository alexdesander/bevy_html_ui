//! Tests of interaction, by topic.
//!
//! Many tests end with random input. The document must then look the same as a
//! fresh build of its tree with the same states.

mod actions;
mod controls;
mod field;
mod focus;
mod navigation;
mod pointer;
mod scroll;
mod select;
mod slider;
mod spatial;

use bevy_reflect::PartialReflect;

use super::*;
use crate::{
    Document, Dom, ElementState, Formatters, NodeId, OwnedValue, Sources, Viewport, dump,
    test_support::{LayOut, Random, bound_source, new_document, sheet},
};

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

/// Sources with one named value, or none.
#[derive(Default)]
struct Named(Option<(&'static str, Box<dyn PartialReflect>)>);

impl Named {
    fn one(name: &'static str, value: Box<dyn PartialReflect>) -> Self {
        Self(Some((name, value)))
    }
}

impl Sources for Named {
    fn revision(&self, name: &str) -> Option<u64> {
        self.value(name).map(|_| 1)
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        let (own, value) = self.0.as_ref()?;
        (*own == name).then_some(&**value)
    }
}

fn handle(document: &mut Document, input: Input) -> Handled {
    handle_with(document, input, &mut MemoryClipboard::default())
}

/// [`handle`] with `clipboard`.
fn handle_with(document: &mut Document, input: Input, clipboard: &mut MemoryClipboard) -> Handled {
    document.handle(input, &Named::default(), &Formatters::new(), clipboard)
}

fn move_to(document: &mut Document, x: f32, y: f32) {
    handle(document, Input::PointerMove { x, y });
}

fn down(document: &mut Document, x: f32, y: f32, clicks: u8) {
    let button = Button::Primary;
    handle(
        document,
        Input::PointerDown {
            x,
            y,
            button,
            clicks,
        },
    );
}

fn up(document: &mut Document, x: f32, y: f32) {
    let button = Button::Primary;
    handle(document, Input::PointerUp { x, y, button });
}

/// The events taken, as `type #id` (the tag for elements without one).
fn log(document: &mut Document) -> Vec<String> {
    let events = document.take_events();
    events
        .iter()
        .map(|event| {
            format!(
                "{} {}",
                event.kind.name(),
                name(document.dom(), event.target)
            )
        })
        .collect()
}

fn name(dom: &Dom, node: NodeId) -> String {
    match dom.id(node) {
        Some(id) => format!("#{id}"),
        None => dom.tag(node).unwrap_or("?").to_owned(),
    }
}

/// The elements with `flag`, by name, in tree order.
fn with(document: &Document, flag: ElementState) -> Vec<String> {
    let dom = document.dom();
    dom.descendants(dom.root())
        .filter(|&node| dom.state(node).contains(flag))
        .map(|node| name(dom, node))
        .collect()
}

/// The actions taken, as `type name element [args]`.
fn actions(document: &mut Document) -> Vec<String> {
    let actions: Vec<Action> = document.take_actions();
    actions
        .iter()
        .map(|action| {
            let args: Vec<String> = action
                .args
                .iter()
                .map(|arg| match arg {
                    OwnedValue::Null => "null".to_owned(),
                    OwnedValue::Bool(value) => value.to_string(),
                    OwnedValue::Number(number) => number.to_string(),
                    OwnedValue::String(text) => format!("{text:?}"),
                    OwnedValue::Data(_) => "data".to_owned(),
                })
                .collect();
            format!(
                "{} {} {} [{}]",
                action.kind.name(),
                action.name,
                name(document.dom(), action.element),
                args.join(", ")
            )
        })
        .collect()
}

fn bound(css: &str, body: &str) -> Document {
    let source = format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>");
    let mut document = bound_source(&source);
    document.set_sheets(vec![sheet(css)]);
    document.set_viewport(VIEWPORT);
    document
}

fn nav(document: &mut Document, nav: Nav) {
    handle(document, Input::Navigate(nav));
}

/// A press or release of `key`, without modifiers and without a physical key.
fn key_input(key: Key, pressed: bool) -> KeyInput {
    KeyInput {
        key,
        code: "".into(),
        pressed,
        repeat: false,
        modifiers: Modifiers::default(),
    }
}

fn id(document: &Document, id: &str) -> NodeId {
    document.dom().element_by_id(id).unwrap()
}

/// The focused element by name, or "none".
fn focused(document: &Document) -> String {
    document
        .focused()
        .map_or("none".to_owned(), |node| name(document.dom(), node))
}

const BOXES: &str = "body { margin: 0 } div { position: absolute } \
    #a { left: 10px; top: 10px; width: 200px; height: 200px } \
    #b { left: 50px; top: 50px; width: 100px; height: 100px } \
    #c { left: 160px; top: 10px; width: 30px; height: 30px }";

/// Dispatches what Rust and updates left pending.
fn flush(document: &mut Document) {
    document.update_bindings(&Named::default(), &Formatters::new());
}

const FOCUS_CSS: &str = "body { margin: 0 } section, div { display: block; padding: 4px } \
    button { display: block; width: 50px; height: 20px; padding: 0; border: 0 } p { margin: 0; height: 20px }";

fn focus_document() -> Document {
    let mut document = new_document(
        FOCUS_CSS,
        "<section id=\"s\"><div id=\"d\"><div id=\"f\" tabindex=\"0\"></div></div></section>\
         <button id=\"b\"></button><p id=\"p\">t</p>",
        VIEWPORT,
    );
    document.paint();
    document
}

const SCROLLER_CSS: &str = "body { margin: 0 } #s { overflow: auto; width: 200px; height: 100px } \
    #s div { height: 50px } #out { height: 20px; margin-top: 50px }";

fn scroller() -> Document {
    let items: String = (0..5)
        .map(|n| format!("<div id=\"i{n}\" tabindex=\"0\"></div>"))
        .collect();
    let mut document = new_document(
        SCROLLER_CSS,
        &format!("<div id=\"s\">{items}</div><div id=\"out\" tabindex=\"0\"></div>"),
        VIEWPORT,
    );
    document.paint();
    document
}

/// Asserts that `document` looks the same as a fresh build of its tree with the
/// same focus and scroll offsets.
fn assert_fresh_with_focus(document: &Document, css: &str) {
    let mut dom = document.dom().clone();
    for node in dom.descendants(dom.root()).collect::<Vec<_>>() {
        let _ = dom.set_owned_state(node, ElementState::FOCUS_FLAGS, false);
    }
    let mut fresh = Document::new(dom);
    fresh.set_sheets(vec![sheet(css)]);
    fresh.set_viewport(document.viewport());
    fresh.paint();
    if let Some(node) = document.focused() {
        assert!(fresh.focus(node));
        // Visibility follows the input before, which a fresh build lacks.
        let visible = document
            .dom()
            .state(node)
            .contains(ElementState::FOCUS_VISIBLE);
        fresh
            .dom_mut()
            .set_owned_state(node, ElementState::FOCUS_VISIBLE, visible)
            .unwrap();
    }
    let dom = document.dom();
    let scrolled: Vec<(NodeId, (f32, f32))> = dom
        .descendants(dom.root())
        .filter_map(|node| Some((node, document.scroll_offset(node)?)))
        .collect();
    fresh.paint();
    for (node, (x, y)) in scrolled {
        fresh.scroll_to(node, x, y);
    }
    fresh.paint();
    for node in dom.descendants(dom.root()) {
        assert_eq!(dom.state(node), fresh.dom().state(node), "{node:?}");
        assert_eq!(document.style(node), fresh.style(node), "{node:?}");
        assert_eq!(
            document.scroll_offset(node),
            fresh.scroll_offset(node),
            "{node:?}"
        );
    }
    assert_eq!(document.focused(), fresh.focused());
    assert_eq!(dump::display_list(document), dump::display_list(&fresh));
}
