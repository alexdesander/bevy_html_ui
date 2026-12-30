//! The small document that `ui_mutate`, `ui_interact` and `ui_motion` change,
//! and the changes that they make to it.
//!
//! A saved input means the same changes only as long as the tables keep their
//! order and length, and as long as [`Subject::change`] reads its bytes in
//! the same way.

use std::sync::Arc;

use bevy_html_ui::{
    Document, Dom, ElementState, ImageBase, ImageState, Location, NodeId, Viewport,
    css::{SheetEntry, Stylesheet},
};

/// The document the changes start from.
pub const DOCUMENT: &str = "<!DOCTYPE html>\n<html><head></head><body>\
    <div class=\"a\"><p>one <span class=\"b\">two</span> three</p>\
    <span class=\"c\">in<div class=\"d\">block</div>line</span></div>\
    <ul><li>x</li><li class=\"e\">y <i class=\"f\">z</i></li></ul>\
    <section><b>bold</b> and <em class=\"a\">it</em></section>\
    <div style=\"display: flex\"><p class=\"b\">f</p>g<em>h</em></div>\
    <p>i<img src=\"a.png\"><img src=\"c.png\" class=\"a\" width=\"9\"></p>\
    <p><input class=\"a\" placeholder=\"p\"><input type=\"checkbox\" checked><input type=\"radio\" name=\"g\">\
    <select class=\"b\"><option>o</option><option selected>pp</option></select><progress value=\"0.5\"></progress>\
    <input type=\"range\" class=\"e\"><button>b</button><label>l</label></p></body></html>";

/// A sheet beside that of the input. It has something of most features.
const FIXED: &str = "body { margin: 0; font: 10px Ahem } .a { padding: 2px } \
    .b { display: inline-block; width: 20px } .c { position: relative; left: 3px } \
    .d { overflow: hidden; height: 5px; border-radius: 3px } .e { z-index: 1; position: relative } \
    .f { display: none } .a::before { content: \"a\" } .b::after { content: \" b\"; display: block } \
    .c::after { content: var(--t, \"c\"); position: absolute } .d::before { content: \"\"; padding: 1px } \
    .e:first-child::before { content: \"e\"; display: inline-block; color: red } \
    .a::before { opacity: .5; box-shadow: 1px 1px 2px red } .b::after { transform: rotate(9deg) } \
    .c::after { opacity: inherit; background: url(texture:t), radial-gradient(red, blue) } \
    .d::before { border: 2px solid; border-image: url(a.png) 1 / 2px / 1px; overflow: hidden; border-radius: 4px } \
    .e { box-shadow: inherit; transform: inherit } .f, progress.c { appearance: none } \
    progress::-webkit-progress-value { background: red } :checked + * { color: blue } \
    :disabled, :indeterminate { margin: 1px } :placeholder-shown { padding: 2px } input.c::before { content: \"c\" } \
    @keyframes spin { to { transform: rotate(360deg) } } \
    @keyframes fade { from { opacity: 0; color: red; --t: \"f\" } 50% { width: 3em; display: none } } \
    .b { animation: fade 1s -250ms } .e::before { animation: spin 2s steps(3) -1s infinite }";

/// The elements that a change creates.
const TAGS: [&str; 14] = [
    "div", "span", "p", "b", "li", "em", "section", "br", "img", "input", "select", "option",
    "progress", "button",
];

/// The classes that [`DOCUMENT`] and [`FIXED`] use.
pub const CLASSES: [&str; 6] = ["a", "b", "c", "d", "e", "f"];

/// The texts that a change sets.
const TEXTS: [&str; 6] = [
    "",
    " ",
    "word",
    "two words",
    "\n x \t",
    "many more words here",
];

/// The attributes that a change sets or removes.
const ATTRIBUTES: [&str; 16] = [
    "data-x",
    "title",
    "id",
    "src",
    "width",
    "height",
    "tabindex",
    "type",
    "value",
    "checked",
    "disabled",
    "name",
    "selected",
    "max",
    "placeholder",
    "size",
];

/// The declarations that a change puts into a `style` attribute.
const STYLES: [(&str, &str); 81] = [
    ("display", "none"),
    ("display", "inline-block"),
    ("display", "flex"),
    ("position", "absolute"),
    ("position", "relative"),
    ("color", "blue"),
    ("width", "30%"),
    ("padding", "1em"),
    ("--w", "3px"),
    ("order", "-1"),
    ("white-space", "pre"),
    ("z-index", "2"),
    (
        "background",
        "linear-gradient(red, 20%, currentcolor 2em) 1px 50% / 3px 1em space content-box",
    ),
    ("background", "none"),
    ("background-image", "none, radial-gradient(red, blue)"),
    ("background-color", "red"),
    ("background", "inherit"),
    (
        "background-image",
        "var(--g, linear-gradient(lime 1em, blue))",
    ),
    ("--g", "linear-gradient(blue, currentcolor 1em), none"),
    ("background-size", "cover, 3px 1em"),
    ("background-repeat", "round space, no-repeat"),
    ("background-origin", "content-box"),
    ("background-image", "url(a.png), linear-gradient(red, blue)"),
    (
        "background",
        "url(b.png) 10% 2px / contain round space content-box",
    ),
    ("--g", "url(a.png)"),
    ("image-rendering", "pixelated"),
    ("object-fit", "cover"),
    ("object-position", "right 1em top"),
    ("height", "50%"),
    ("max-width", "100%"),
    ("min-height", "20px"),
    ("flex", "1"),
    ("vertical-align", "top"),
    ("--t", "\"x\" \"y z\""),
    ("--t", "none"),
    ("content", "\"c\""),
    ("border", "3px solid red"),
    ("border-image", "url(a.png) 2 fill / 3px / 1px round"),
    (
        "border-image",
        "linear-gradient(red, currentcolor) 30% space stretch",
    ),
    ("border-image-source", "none"),
    ("box-shadow", "1px 2px 3px 1em, inset 0 0 2px blue"),
    ("box-shadow", "inherit"),
    ("box-shadow", "none"),
    ("transform", "rotate(30deg)"),
    ("transform", "translate(50%, 1em) scale(2)"),
    ("transform", "scale(0)"),
    ("transform", "none"),
    ("transform", "inherit"),
    ("transform-origin", "left 1em"),
    ("opacity", "0.5"),
    ("opacity", "30%"),
    ("opacity", "0"),
    ("opacity", "1"),
    ("opacity", "inherit"),
    ("overflow", "hidden"),
    ("overflow", "clip visible"),
    ("border-radius", "50% 3px / 1em"),
    ("border-radius", "0"),
    ("border-image-source", "url(texture:t)"),
    ("border-image-slice", "30% 1 fill"),
    ("border-image-width", "1 auto 20%"),
    ("border-image-outset", "1.5 1em"),
    ("border-image-repeat", "space repeat"),
    ("background-position", "right 1em bottom 5%, 1px"),
    ("background-clip", "padding-box, content-box"),
    (
        "background-image",
        "url(texture:t), radial-gradient(circle at 1em, red, 20%, blue)",
    ),
    ("transform", "skewX(80deg) matrix(1, 0, 0, -1, 1, 2)"),
    ("transform", "scale(1e-20) translate(1e30px)"),
    ("transform-origin", "initial"),
    ("image-rendering", "auto"),
    ("object-fit", "scale-down"),
    ("pointer-events", "none"),
    ("pointer-events", "auto"),
    ("cursor", "pointer"),
    ("cursor", "inherit"),
    ("animation", "spin 1s linear infinite"),
    (
        "animation",
        "fade 300ms -100ms 2 alternate both, spin 2s -500ms",
    ),
    ("animation-play-state", "paused"),
    ("animation-name", "none"),
    ("animation", "fade 0s forwards"),
    ("animation-delay", "-1.2s"),
];

/// The sources that a change gives an `<img>`.
const SOURCES: [&str; 6] = ["a.png", "b.png", " c.png", "", "d.png", "texture:t"];

/// The states that a change gives an image.
const IMAGE_STATES: [ImageState; 5] = [
    ImageState::Loading,
    ImageState::Failed,
    ImageState::Loaded {
        width: 7,
        height: 3,
    },
    ImageState::Loaded {
        width: 0,
        height: 5,
    },
    ImageState::Loaded {
        width: u32::MAX,
        height: 1,
    },
];

/// The width, height and scale of the viewports that a change sets.
const VIEWPORTS: [(f32, f32, f32); 3] = [
    (800.0, 600.0, 1.0),
    (250.0, 300.0, 1.0),
    (500.0, 200.0, 2.0),
];

pub fn sheet(css: &str) -> SheetEntry {
    SheetEntry {
        sheet: Arc::new(Stylesheet::parse(css, Location { line: 1, column: 1 }).0),
        conditions: Vec::new(),
        base: ImageBase::Document,
    }
}

/// The sets of sheets that a change picks from. The first one is that of a new
/// document. `css` is the sheet of the input.
pub fn sheet_sets(css: &str) -> [Vec<SheetEntry>; 4] {
    [
        vec![sheet(FIXED), sheet(css)],
        vec![sheet(css)],
        vec![sheet(FIXED)],
        Vec::new(),
    ]
}

/// The root element, the body and the nodes below the body.
pub fn nodes(dom: &Dom) -> Vec<NodeId> {
    let root = dom
        .document_element()
        .expect("the document has a root element");
    let body = dom.body().expect("the document has a body");
    [root, body]
        .into_iter()
        .chain(dom.descendants(body))
        .collect()
}

/// A document that changes, with what the document itself does not tell.
pub struct Subject<'a> {
    pub document: Document,
    /// The sheets that the document has.
    pub sheets: Vec<SheetEntry>,
    /// The generation of the fonts, which some changes move on.
    pub generation: u64,
    /// The sets that a change of the sheets picks from.
    sets: &'a [Vec<SheetEntry>],
    /// An element outside of the tree. A node that is moved into it waits
    /// there to come back.
    holder: NodeId,
}

impl<'a> Subject<'a> {
    /// A document with the first of `sets`, in a viewport of 800x600. `build`
    /// makes the document from the tree.
    pub fn new(
        mut dom: Dom,
        sets: &'a [Vec<SheetEntry>],
        build: impl FnOnce(Dom) -> Document,
    ) -> Subject<'a> {
        let holder = dom.create_element("div").expect("the document has room");
        let mut document = build(dom);
        let sheets = sets[0].clone();
        document.set_sheets(sheets.clone());
        document.set_viewport(Viewport {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        });
        Subject {
            document,
            sheets,
            generation: 0,
            sets,
            holder,
        }
    }

    /// Makes the change `[kind, a, b, c]`. Returns whether it was one: the
    /// kind 11 changes nothing and asks for a check.
    pub fn change(&mut self, [kind, a, b, c]: [usize; 4]) -> bool {
        let all = nodes(self.document.dom());
        let node = all[a % all.len()];
        let other = all[b % all.len()];
        // The root element and the body stay.
        let fixed = a % all.len() < 2;
        let dom = self.document.dom_mut();
        match kind % 16 {
            0 => {
                if let Ok(element) = dom.create_element(TAGS[b % TAGS.len()]) {
                    let _ = dom.add_class(element, CLASSES[c % CLASSES.len()]);
                    let _ = dom.append_child(node, element);
                }
            }
            1 => {
                if let Ok(text) = dom.create_text(TEXTS[b % TEXTS.len()]) {
                    let before = dom.children(node).nth(c);
                    let _ = dom.insert_before(node, text, before);
                }
            }
            2 => {
                let before = dom.children(other).nth(c);
                let _ = dom.insert_before(other, node, before);
            }
            3 if !fixed => dom.remove(node),
            4 => {
                let _ = dom.set_text(node, TEXTS[b % TEXTS.len()]);
            }
            5 => {
                let class = CLASSES[b % CLASSES.len()];
                let on = !dom.has_class(node, class);
                let _ = dom.toggle_class(node, class, on);
            }
            6 => change_attribute(dom, node, b, c),
            7 => {
                let (property, value) = STYLES[b % STYLES.len()];
                if c % 3 == 0 {
                    let _ = dom.remove_style_property(node, property);
                } else {
                    let _ = dom.set_style_property(node, property, value);
                }
            }
            8 => self.change_state(node, b, c),
            9 => {
                let (width, height, scale) = VIEWPORTS[b % VIEWPORTS.len()];
                self.document.set_viewport(Viewport {
                    width,
                    height,
                    scale,
                });
            }
            10 => {
                self.sheets = self.sets[b % self.sets.len()].clone();
                self.document.set_sheets(self.sheets.clone());
                if c % 4 == 0 {
                    self.generation += 1;
                }
            }
            11 => return false,
            12 if !fixed => {
                let _ = dom.append_child(self.holder, node);
            }
            13 => {
                let waiting = dom.descendants(self.holder).nth(c);
                if let Some(waiting) = waiting {
                    let _ = dom.append_child(other, waiting);
                }
            }
            14 => {
                self.document.update_styles();
            }
            15 => {
                let image = self.document.images().nth(b % 4).map(|image| image.id);
                if let Some(image) = image {
                    self.document
                        .set_image(image, IMAGE_STATES[c % IMAGE_STATES.len()]);
                }
            }
            _ => {}
        }
        true
    }

    /// Changes the state of `node` as a game does from Rust, which fires no
    /// events.
    fn change_state(&mut self, node: NodeId, b: usize, c: usize) {
        let dom = self.document.dom_mut();
        match b % 7 {
            // Not `FOCUS`, which moves only through `focus` and `blur`.
            0 => {
                let _ = dom.set_state(node, ElementState::HOVER, c % 2 == 0);
            }
            1 => {
                self.document.focus(node);
            }
            2 => {
                dom.set_value(node, ["", "7", "o", "xx"][c % 4]);
            }
            3 => {
                dom.set_checked(node, c % 2 == 0);
            }
            4 => {
                dom.set_selected_index(node, Some(c % 3).filter(|&index| index < 2));
            }
            5 => {
                dom.set_indeterminate(node, c % 2 == 0);
            }
            _ => self.document.blur(),
        }
    }
}

fn change_attribute(dom: &mut Dom, node: NodeId, b: usize, c: usize) {
    let name = ATTRIBUTES[b % ATTRIBUTES.len()];
    let value = match name {
        "src" => SOURCES[c % SOURCES.len()],
        "width" | "height" => ["0", "7", "30%", "x"][c % 4],
        "tabindex" => ["0", "-1", "2", "x"][c % 4],
        "type" => ["radio", "checkbox", "range", "text", "password"][c % 5],
        "value" | "max" | "size" => ["0", "3.5", "x", ""][c % 4],
        _ => "v",
    };
    let _ = match c % 3 {
        0 => dom.remove_attribute(node, name),
        _ => dom.set_attribute(node, name, value),
    };
}
