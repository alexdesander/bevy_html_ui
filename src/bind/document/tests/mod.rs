//! Bindings applied to documents.

#[cfg(feature = "fluent")]
mod fluent;
mod limits;
mod markup;
mod random;
mod snapshots;
mod templates;
mod translation;
mod updates;

use std::{borrow::Cow, cell::Cell, collections::HashMap, fmt::Write};

use bevy_reflect::{PartialReflect, Reflect};

use super::snapshot::SNAPSHOT_STEPS;
use crate::{
    Diagnostic, Document, Dom, Location, NodeId, NodeKind, Viewport,
    bind::{Expression, Formatters, Number, Scope, Sources, Template, Value},
    css::SelectorList,
    dump,
    html::{self, is_binding_attribute},
    limits::{
        MAX_ATTRIBUTES, MAX_BINDINGS, MAX_LOOP_COPIES, MAX_LOOP_ENTRIES, MAX_NODES,
        MAX_SNAPSHOT_BYTES, MAX_SNAPSHOT_VALUES, MAX_SOURCES,
    },
    test_support::{Random, TestFonts, bound_source, sheet},
};

#[derive(Reflect, Clone, Default)]
struct Item {
    name: String,
}

#[derive(Reflect, Clone, Default, PartialEq)]
enum State {
    #[default]
    Alive,
    Dead,
}

/// A list entry with fields and a list of its own, for nested loops.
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
    color: String,
    items: Vec<String>,
    target: Option<Item>,
    state: State,
    bags: Vec<Bag>,
}

#[derive(Reflect, Clone, Default)]
struct Quest {
    n: u8,
}

fn player() -> Player {
    Player {
        hp: 5,
        speed: 0.1,
        name: "Ann".into(),
        alive: true,
        color: "red".into(),
        items: vec!["Sword".into()],
        target: None,
        state: State::Alive,
        bags: Vec::new(),
    }
}

/// Named values with revisions, counting the calls.
#[derive(Default)]
struct TestSources {
    map: HashMap<&'static str, (Box<dyn PartialReflect>, u64)>,
    next: u64,
    revisions: Cell<usize>,
    values: Cell<usize>,
}

impl TestSources {
    fn with(name: &'static str, value: impl PartialReflect) -> TestSources {
        let mut sources = TestSources::default();
        sources.set(name, value);
        sources
    }

    fn set(&mut self, name: &'static str, value: impl PartialReflect) {
        self.next += 1;
        self.map.insert(name, (Box::new(value), self.next));
    }

    /// Changes the value of `name`, a `T`, moving its revision.
    fn change<T: Reflect>(&mut self, name: &'static str, change: impl FnOnce(&mut T)) {
        self.next += 1;
        let (value, revision) = self.map.get_mut(name).unwrap();
        change(value.try_downcast_mut::<T>().unwrap());
        *revision = self.next;
    }
}

impl Sources for TestSources {
    fn revision(&self, name: &str) -> Option<u64> {
        self.revisions.set(self.revisions.get() + 1);
        self.map.get(name).map(|(_, revision)| *revision)
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        self.values.set(self.values.get() + 1);
        self.map.get(name).map(|(value, _)| &**value)
    }
}

impl<'a> Scope<'a> for &'a TestSources {
    fn get(&self, name: &str) -> Option<Value<'a>> {
        let value = self.map.get(name).map(|(value, _)| &**value);
        Some(value.map_or(Value::Null, Value::from_reflect))
    }
}

fn source(body: &str) -> String {
    format!("<!DOCTYPE html>\n<html><head></head><body>\n{body}\n</body></html>")
}

fn bound(body: &str) -> Document {
    bound_source(&source(body))
}

fn apply(document: &mut Document, sources: &TestSources) -> Vec<Diagnostic> {
    document.update_bindings(sources, &Formatters::new())
}

fn by_id(document: &Document, id: &str) -> NodeId {
    document.dom().element_by_id(id).unwrap()
}

fn attribute<'d>(document: &'d Document, id: &str, name: &str) -> Option<&'d str> {
    document.dom().attribute(by_id(document, id), name)
}

fn text(document: &Document, id: &str) -> String {
    document.dom().text_content(by_id(document, id))
}

/// The line and column of the `nth` occurrence of `needle` in `source`.
fn find(source: &str, needle: &str, nth: usize) -> Location {
    let offset = source.match_indices(needle).nth(nth).unwrap().0;
    let before = &source[..offset];
    let line = before.matches('\n').count() as u32 + 1;
    let column = before.rsplit('\n').next().unwrap().chars().count() as u32 + 1;
    Location { line, column }
}
