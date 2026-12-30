//! A document whose data changed equals one that is built anew from the same
//! data.
//!
//! An input drives a generator ([`Bytes`]) of three things: a small document
//! with templates, `data-*` attributes, nested loops and controls bound both
//! ways; changes to its data; and input to its controls, whose writes go into
//! the data.
//!
//! After every round the tree and the styles must equal those of a new
//! document. So must the values of the controls, as long as every write so far
//! went into the data.
//!
//! To seed the corpus, from the repository root:
//!
//! ```sh
//! mkdir -p fuzz/corpus/ui_bind
//! printf '\x03\x01\x05\x02\x07\x00\x04\x09\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c' > fuzz/corpus/ui_bind/sequence
//! ```

#![no_main]

use std::{collections::HashMap, fmt::Write};

use bevy_html_ui::{
    ControlKind, Document, Formatters, Input, MemoryClipboard, Nav, NodeId, Sources, WriteError,
    WriteErrorKind, dump, html,
};
use bevy_reflect::{PartialReflect, Reflect};
use libfuzzer_sys::fuzz_target;

/// The largest input, in bytes.
const MAX_INPUT: usize = 512;

#[derive(Reflect, Clone, Default)]
struct Item {
    name: String,
}

#[derive(Reflect, Clone, Default)]
enum State {
    #[default]
    Alive,
    Dead,
    Hit(u8),
}

#[derive(Reflect, Clone, Default)]
struct Bag {
    name: String,
    open: bool,
    items: Vec<String>,
}

#[derive(Reflect, Clone, Default)]
struct Player {
    hp: i32,
    speed: f32,
    name: String,
    alive: bool,
    items: Vec<String>,
    target: Option<Item>,
    state: State,
    stats: HashMap<String, i64>,
    bags: Vec<Bag>,
}

/// The expressions of documents, besides those from the input. The last ones
/// read the names of loops, which are unknown or null outside of them.
const EXPRESSIONS: [&str; 22] = [
    "p.hp",
    "p.hp * 2 + 'px'",
    "p.name | upper",
    "p.alive",
    "!p.alive",
    "p.items[p.hp]",
    "p.items | len",
    "p.target.name",
    "p.nope",
    "p.items",
    "q",
    "q > 2 ? 'big' : null",
    "p.speed | format(1)",
    "p.stats['a']",
    "p.state == 'Dead'",
    "p.state.0",
    "it",
    "i",
    "i % 2 == 0",
    "bag.name",
    "bag.open",
    "bag.items | len",
];

/// The loops of documents.
const LOOPS: [&str; 5] = [
    "it, i : p.items",
    "bag : p.bags",
    "it, i : bag.items",
    "p : p.items",
    "it : p.bags[0].items",
];

/// The paths that controls are bound to both ways. Some do not convert, lead
/// nowhere or read null.
const PATHS: [&str; 15] = [
    "p.name",
    "p.hp",
    "p.speed",
    "p.alive",
    "p.items[0]",
    "p.items[i]",
    "it",
    "bag.name",
    "bag.open",
    "bag.items[0]",
    "p.stats['a']",
    "p.target.name",
    "p.state",
    "q",
    "p.bags[0].open",
];

/// Reads the input byte by byte, and zeros after its end.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn next(&mut self) -> u8 {
        let (&first, rest) = self.0.split_first().unwrap_or((&0, &[]));
        self.0 = rest;
        first
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::from(self.next()) % bound
    }

    /// An expression from the list, or up to 12 bytes of the input.
    fn expression(&mut self) -> String {
        let pick = self.next();
        if pick < 240 {
            return EXPRESSIONS[usize::from(pick) % EXPRESSIONS.len()].to_owned();
        }
        let length = self.below(12).min(self.0.len());
        let (raw, rest) = self.0.split_at(length);
        self.0 = rest;
        String::from_utf8_lossy(raw)
            .chars()
            .filter(|c| !matches!(c, '"' | '<' | '&' | '\0'))
            .collect()
    }

    /// A path from the list, or now and then an expression.
    fn path(&mut self) -> String {
        if self.below(16) == 0 {
            return self.expression();
        }
        PATHS[self.below(PATHS.len())].to_owned()
    }

    fn template(&mut self) -> String {
        let mut text = String::new();
        for _ in 0..1 + self.below(3) {
            if self.below(2) == 0 {
                text.push_str(["a ", " ", "x", ""][self.below(4)]);
            } else {
                let _ = write!(text, "{{{{{}}}}}", self.expression());
            }
        }
        text
    }
}

/// Appends a control that is bound both ways.
fn write_control(bytes: &mut Bytes, out: &mut String) {
    let path = bytes.path();
    let _ = match bytes.below(6) {
        0 => write!(out, "<input data-value=\"{path}\">"),
        1 => write!(out, "<input type=password data-value=\"{path}\">"),
        2 => write!(
            out,
            "<input type=range min=-3 max=300 data-value=\"{path}\">"
        ),
        3 => write!(out, "<input type=checkbox data-checked=\"{path}\">"),
        4 => {
            let value = ["Alive", "Dead", "3", "true", "Ann"][bytes.below(5)];
            write!(
                out,
                "<input type=radio name=r value=\"{value}\" data-checked=\"{path}\">"
            )
        }
        _ => write!(
            out,
            "<select data-value=\"{path}\"><option>Alive</option><option>Dead</option><option>3</option></select>"
        ),
    };
}

/// Appends a control, or an element with bindings and at most `depth` levels of
/// elements in it.
fn write_element(bytes: &mut Bytes, depth: usize, out: &mut String) {
    if bytes.below(4) == 0 {
        return write_control(bytes, out);
    }
    let tag = ["div", "span", "b"][bytes.below(3)];
    let _ = write!(out, "<{tag}");
    let mut names = Vec::new();
    for _ in 0..bytes.below(5) {
        let (name, value) = match bytes.below(10) {
            0 => ("class".to_owned(), bytes.template()),
            1 => ("style".to_owned(), format!("width: {}", bytes.template())),
            2 => (
                format!("data-class-{}", ["a", "b", "big"][bytes.below(3)]),
                bytes.expression(),
            ),
            3 => (
                format!(
                    "data-style-{}",
                    ["width", "color", "display"][bytes.below(3)]
                ),
                bytes.expression(),
            ),
            4 => (
                format!("data-attr-{}", ["title", "class", "style"][bytes.below(3)]),
                bytes.expression(),
            ),
            5 => ("data-show".to_owned(), bytes.expression()),
            6 => ("title".to_owned(), bytes.template()),
            7 => ("id".to_owned(), bytes.template()),
            8 => (
                "data-for".to_owned(),
                LOOPS[bytes.below(LOOPS.len())].to_owned(),
            ),
            _ => ("data-if".to_owned(), bytes.expression()),
        };
        if !names.contains(&name) {
            let _ = write!(out, " {name}=\"{value}\"");
            names.push(name);
        }
    }
    out.push('>');
    for _ in 0..bytes.below(3) {
        if depth > 0 && bytes.below(2) == 0 {
            write_element(bytes, depth - 1, out);
        } else {
            out.push_str(&bytes.template());
            out.push_str("<!---->");
        }
    }
    let _ = write!(out, "</{tag}>");
}

/// The data of a document, with a revision that counts its changes.
#[derive(Default)]
struct Data {
    player: Player,
    q: Option<u8>,
    revision: u64,
}

impl Sources for Data {
    fn revision(&self, name: &str) -> Option<u64> {
        match name {
            "p" => Some(self.revision),
            "q" => self.q.map(|_| self.revision),
            _ => None,
        }
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        match name {
            "p" => Some(&self.player),
            "q" => self.q.as_ref().map(|q| q as &dyn PartialReflect),
            _ => None,
        }
    }
}

/// Makes a change to the data.
fn change(bytes: &mut Bytes, data: &mut Data) {
    let value = bytes.next();
    data.revision += 1;
    // Sometimes only the revision moves.
    if value % 5 == 0 {
        return;
    }
    let player = &mut data.player;
    match bytes.below(13) {
        9 => player.bags.push(Bag {
            name: ["A", "", "b c"][usize::from(value) % 3].into(),
            open: value % 2 == 0,
            items: (0..value % 4).map(|i| format!("b{i}")).collect(),
        }),
        10 => match value % 3 {
            0 => player.bags.clear(),
            1 => player.bags.reverse(),
            _ => {
                player.bags.pop();
            }
        },
        11 => {
            let count = player.bags.len().max(1);
            if let Some(bag) = player.bags.get_mut(usize::from(value) % count) {
                match value % 3 {
                    0 => bag.open = !bag.open,
                    1 => bag.items.push("n".into()),
                    _ => bag.items.reverse(),
                }
            }
        }
        12 => player.items.reverse(),
        0 => player.hp = i32::from(value as i8),
        1 => player.speed = f32::from(value) / 3.0,
        2 => player.name = ["", "Ann", "a b", "x;y"][usize::from(value) % 4].into(),
        3 => player.alive = !player.alive,
        4 => player.items = (0..value % 4).map(|i| format!("i{i}")).collect(),
        5 => {
            player.target = (value % 2 == 0).then(|| Item {
                name: "Wolf".into(),
            })
        }
        6 => {
            player.state = match value % 3 {
                0 => State::Alive,
                1 => State::Dead,
                _ => State::Hit(value),
            }
        }
        7 => {
            player.stats.insert("a".into(), i64::from(value));
        }
        _ => data.q = (value % 3 != 0).then_some(value),
    }
}

/// Clicks, types into or steps one of the controls. Leaves out selects, and
/// controls whose path is not one of [`PATHS`].
fn use_control(bytes: &mut Bytes, document: &mut Document, data: &Data, formatters: &Formatters) {
    let dom = document.dom();
    let controls: Vec<(NodeId, ControlKind)> = dom
        .descendants(dom.root())
        .filter_map(|node| Some((node, dom.control_kind(node)?)))
        .filter(|(_, kind)| *kind != ControlKind::Select && *kind != ControlKind::Option)
        // A control whose binding does not compile would change apart from the
        // data.
        .filter(|&(node, _)| {
            let path = dom
                .attribute(node, "data-value")
                .or(dom.attribute(node, "data-checked"));
            path.is_some_and(|path| PATHS.contains(&path))
        })
        .collect();
    if controls.is_empty() {
        return;
    }
    let (node, kind) = controls[bytes.below(controls.len())];
    document.focus(node);
    let inputs = match kind {
        ControlKind::Text | ControlKind::Password => {
            vec![Input::Text(["a", "7", "x y"][bytes.below(3)].into())]
        }
        ControlKind::Range => vec![Input::Navigate(if bytes.below(2) == 0 {
            Nav::Left
        } else {
            Nav::Right
        })],
        _ => vec![
            Input::Navigate(Nav::ActivatePress),
            Input::Navigate(Nav::ActivateRelease),
        ],
    };
    for input in inputs {
        document.handle(input, data, formatters, &mut MemoryClipboard::default());
    }
}

/// Applies the document's writes to the data. Returns whether all went in.
fn write_back(document: &mut Document, data: &mut Data) -> bool {
    let mut all = true;
    for write in document.take_writes() {
        let result = match (write.source(), data.q.as_mut()) {
            ("p", _) => write.apply(&mut data.player),
            ("q", Some(q)) => write.apply(q),
            // `q` has no value while it is `None`, like a resource that is
            // missing, and other names never have one.
            (name, _) => Err(WriteError {
                kind: WriteErrorKind::NoSource,
                message: format!("no `{name}`"),
            }),
        };
        all &= result.is_ok();
        if result.is_ok() {
            data.revision += 1;
        }
        document.report_write(&write, result);
    }
    all
}

/// A new document with its bindings applied. `None` if `source` does not parse.
fn built(source: &str, data: &Data, formatters: &Formatters) -> Option<Document> {
    let parsed = html::parse(source).ok()?;
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes)
        .with_binding_locations(parsed.binding_locations);
    document.update_bindings(data, formatters);
    document.update_styles();
    Some(document)
}

fuzz_target!(|input: &[u8]| {
    if input.len() > MAX_INPUT {
        return;
    }
    let mut bytes = Bytes(input);
    let mut body = String::new();
    for _ in 0..1 + bytes.below(3) {
        write_element(&mut bytes, 2, &mut body);
    }
    let source = format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>");
    let formatters = Formatters::new();
    let mut data = Data::default();
    // Expressions from the input may make markup that does not parse.
    let Some(mut document) = built(&source, &data, &formatters) else {
        return;
    };
    // Whether every write so far went into the data. Only then does a new
    // document show what the controls do.
    let mut agreed = true;
    while !bytes.0.is_empty() {
        for _ in 0..bytes.below(3) {
            use_control(&mut bytes, &mut document, &data, &formatters);
        }
        // A new document has no focus.
        document.blur();
        agreed &= write_back(&mut document, &mut data);
        for _ in 0..bytes.below(3) {
            change(&mut bytes, &mut data);
        }
        let diagnostics = document.update_bindings(&data, &formatters);
        // A path can fail before there is a write. That is only reported.
        agreed &= !diagnostics.iter().any(|diagnostic| {
            diagnostic
                .message
                .starts_with("the two-way binding cannot write")
        });
        document.update_styles();
        let fresh = built(&source, &data, &formatters).expect("the document parsed before");
        compare(&document, &fresh, agreed, &source);
    }
});

/// Checks that both documents have the same tree and styles, and controls with
/// the same values if they `agreed` with the data.
fn compare(document: &Document, fresh: &Document, agreed: bool, source: &str) {
    let (dom, other) = (document.dom(), fresh.dom());
    assert_eq!(dump::tree(dom), dump::tree(other), "{source}");
    let pairs = dom
        .descendants(dom.root())
        .zip(other.descendants(other.root()));
    for (node, other) in pairs {
        // The style of a control can show a value that did not go into the
        // data.
        if agreed || dom.control_kind(node).is_none() {
            assert!(document.style(node) == fresh.style(other), "{source}");
        }
    }
    if agreed {
        assert_eq!(dump::controls(dom), dump::controls(other), "{source}");
    }
}
