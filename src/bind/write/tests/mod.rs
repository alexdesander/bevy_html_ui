//! Two-way bindings, from input at a control to the data and back.

mod controls;
mod conversion;
mod radios;
mod random;
mod random_with_tree;
mod typing;

use std::{borrow::Cow, collections::HashMap};

use bevy_reflect::{PartialReflect, Reflect};
use smol_str::SmolStr;

use super::{Write, WriteError, WriteErrorKind, WriteValue};
use crate::{
    Diagnostic, Document, Input, Key, KeyInput, Location, Modifiers, Nav, NodeId, Viewport,
    bind::{Formatters, Sources},
    dump,
    test_support::{LayOut, Random, bound_source, sheet},
};

#[derive(Reflect, Clone, Debug, PartialEq, Default)]
enum Difficulty {
    #[default]
    Easy,
    Normal,
    Hard,
    Custom(u8),
}

#[derive(Reflect, Clone, Debug, PartialEq, Default)]
struct Channel {
    name: String,
    volume: f32,
}

#[derive(Reflect, Clone, Debug, PartialEq, Default)]
struct Settings {
    name: String,
    secret: SmolStr,
    title: Cow<'static, str>,
    volume: f32,
    level: u8,
    count: i32,
    scale: f64,
    music: bool,
    difficulty: Difficulty,
    gamma: Option<f32>,
    channels: Vec<Channel>,
    keys: HashMap<String, u32>,
    pair: (u16, bool),
}

fn settings() -> Settings {
    Settings {
        name: "Ann".into(),
        secret: "pw".into(),
        title: Cow::Borrowed("Hi"),
        volume: 0.5,
        level: 3,
        count: -2,
        scale: 1.5,
        music: true,
        difficulty: Difficulty::Normal,
        gamma: None,
        channels: vec![
            Channel {
                name: "music".into(),
                volume: 0.25,
            },
            Channel {
                name: "voice".into(),
                volume: 0.75,
            },
        ],
        keys: HashMap::from([("jump".to_owned(), 32)]),
        pair: (7, false),
    }
}

/// The settings as the source `settings`, with a revision that moves with
/// each change.
struct Data {
    settings: Settings,
    revision: u64,
}

impl Data {
    fn new() -> Data {
        Data {
            settings: settings(),
            revision: 1,
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.revision += 1;
    }
}

impl Sources for Data {
    fn revision(&self, name: &str) -> Option<u64> {
        (name == "settings").then_some(self.revision)
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        (name == "settings").then_some(&self.settings as &dyn PartialReflect)
    }
}

const CSS: &str =
    "body { margin: 0; font: 10px Ahem } input, select { display: block; font: 10px Ahem }";

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 600.0,
    scale: 1.0,
};

fn page(body: &str, data: &Data) -> (Document, Vec<Diagnostic>) {
    let source = format!("<!DOCTYPE html>\n<html><head></head><body>\n{body}\n</body></html>");
    let mut document = bound_source(&source);
    document.set_sheets(vec![sheet(CSS)]);
    document.set_viewport(VIEWPORT);
    let diagnostics = document.update_bindings(data, &Formatters::new());
    document.paint();
    (document, diagnostics)
}

fn id(document: &Document, id: &str) -> NodeId {
    document.dom().element_by_id(id).unwrap()
}

fn value(document: &Document, name: &str) -> String {
    document.dom().value(id(document, name)).unwrap()
}

fn checked(document: &Document, name: &str) -> bool {
    document.dom().checked(id(document, name))
}

fn handle(document: &mut Document, data: &Data, input: Input) {
    document.handle(
        input,
        data,
        &Formatters::new(),
        &mut crate::MemoryClipboard::default(),
    );
}

/// Focuses `name` and appends `text`, including in a multiline field.
fn type_into(document: &mut Document, data: &Data, name: &str, text: &str) {
    document.focus(id(document, name));
    let end = KeyInput {
        key: Key::End,
        code: "End".into(),
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    };
    handle(document, data, Input::Key(end));
    handle(document, data, Input::Text(text.into()));
}

fn press(document: &mut Document, data: &Data, key: Key) {
    let input = KeyInput {
        key,
        code: "".into(),
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    handle(document, data, Input::Key(input));
}

/// Focuses `name` and clicks it with the activation keys.
fn activate(document: &mut Document, data: &Data, name: &str) {
    document.focus(id(document, name));
    handle(document, data, Input::Navigate(Nav::ActivatePress));
    handle(document, data, Input::Navigate(Nav::ActivateRelease));
}

/// Focuses `name` and steps it with `nav`.
fn step(document: &mut Document, data: &Data, name: &str, nav: Nav) {
    document.focus(id(document, name));
    handle(document, data, Input::Navigate(nav));
}

/// Applies the queued writes to the data as the plugin does, then the
/// bindings and an update: the results, and the diagnostics.
fn frame(
    document: &mut Document,
    data: &mut Data,
) -> (Vec<Result<(), WriteError>>, Vec<Diagnostic>) {
    let mut results = Vec::new();
    for write in document.take_writes() {
        assert_eq!(write.source(), "settings");
        let result = write.apply(&mut data.settings);
        if result.is_ok() {
            data.revision += 1;
        }
        document.report_write(&write, result.clone());
        results.push(result);
    }
    let diagnostics = document.update_bindings(data, &Formatters::new());
    document.paint();
    (results, diagnostics)
}

fn kinds(results: &[Result<(), WriteError>]) -> Vec<Option<WriteErrorKind>> {
    results
        .iter()
        .map(|result| result.as_ref().err().map(|error| error.kind))
        .collect()
}

fn messages(diagnostics: &[Diagnostic]) -> Vec<(u32, u32, &str)> {
    diagnostics
        .iter()
        .map(|d| (d.location.line, d.location.column, d.message.as_str()))
        .collect()
}
