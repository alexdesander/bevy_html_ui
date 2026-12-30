//! Expressions and templates without a document.

mod formatters;
mod operators;
mod parsing;
mod paths;
mod random;
mod template;
mod values;

use std::{borrow::Cow, collections::HashMap};

use bevy_reflect::{PartialReflect, Reflect};
use smol_str::SmolStr;

use super::{EvalError, EvalErrorKind, Expression, Formatters, Number, Scope, Template, Value};
use crate::{
    limits::{MAX_BOUND_TEXT_BYTES, MAX_EXPRESSION_BYTES, MAX_EXPRESSION_DEPTH},
    test_support::Random,
};

#[derive(Reflect)]
struct Position(f32, f32);

#[derive(Reflect)]
struct Item {
    name: String,
    count: u16,
}

#[derive(Reflect)]
enum State {
    Alive,
    Dead,
}

#[derive(Reflect)]
enum Effect {
    Clear,
    Burning { damage: f32, turns: u8 },
    Frozen(u8),
}

#[derive(Reflect)]
struct Integers {
    i8: i8,
    i16: i16,
    i32: i32,
    i64: i64,
    i128: i128,
    isize: isize,
    u8: u8,
    u16: u16,
    u32: u32,
    u64: u64,
    u128: u128,
    usize: usize,
}

#[derive(Reflect)]
struct Player {
    hp: i32,
    max: u32,
    speed: f32,
    ratio: f64,
    name: String,
    tag: SmolStr,
    title: &'static str,
    motto: Cow<'static, str>,
    alive: bool,
    position: Position,
    pair: (u8, String),
    items: Vec<Item>,
    empty: Vec<u8>,
    slots: [u8; 3],
    stats: HashMap<String, i64>,
    names: HashMap<u32, String>,
    words: HashMap<&'static str, u8>,
    state: State,
    burning: Effect,
    frozen: Effect,
    clear: Effect,
    target: Option<Item>,
    nothing: Option<u8>,
    nested: Option<Option<u8>>,
    integers: Integers,
}

fn player() -> Player {
    Player {
        hp: 15,
        max: 40,
        speed: 0.1,
        ratio: 0.1,
        name: "Ann".into(),
        tag: SmolStr::new("ace"),
        title: "Captain",
        motto: Cow::Borrowed("Onward"),
        alive: true,
        position: Position(1.5, -2.0),
        pair: (7, "seven".into()),
        items: vec![
            Item {
                name: "Sword".into(),
                count: 1,
            },
            Item {
                name: "Potion".into(),
                count: 3,
            },
        ],
        empty: Vec::new(),
        slots: [4, 5, 6],
        stats: HashMap::from([("str".to_owned(), 12), ("dex".to_owned(), 9)]),
        names: HashMap::from([(1, "one".to_owned()), (20, "twenty".to_owned())]),
        words: HashMap::from([("a", 1)]),
        state: State::Dead,
        burning: Effect::Burning {
            damage: 2.5,
            turns: 3,
        },
        frozen: Effect::Frozen(4),
        clear: Effect::Clear,
        target: Some(Item {
            name: "Wolf".into(),
            count: 2,
        }),
        nothing: None,
        nested: Some(Some(8)),
        integers: Integers {
            i8: i8::MIN,
            i16: i16::MIN,
            i32: i32::MIN,
            i64: i64::MAX,
            i128: i128::MIN,
            isize: isize::MIN,
            u8: u8::MAX,
            u16: u16::MAX,
            u32: u32::MAX,
            u64: u64::MAX,
            u128: u128::MAX,
            usize: usize::MAX,
        },
    }
}

/// Names bound to values.
struct Names<'a>(Vec<(&'static str, Value<'a>)>);

impl<'a> Scope<'a> for Names<'a> {
    fn get(&self, name: &str) -> Option<Value<'a>> {
        self.0
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| value.clone())
    }
}

/// Evaluates `source` with `player()` as `p`, and gives its text.
fn text_with(source: &str, formatters: &Formatters) -> Result<String, EvalErrorKind> {
    let player = player();
    let scope = Names(vec![("p", Value::from_reflect(&player))]);
    let expression = Expression::parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    let mut out = String::new();
    expression
        .evaluate(&scope, formatters, None)
        .and_then(|value| value.to_text(&mut out))
        .map_err(|error| error.kind)?;
    Ok(out)
}

fn text(source: &str) -> Result<String, EvalErrorKind> {
    text_with(source, &Formatters::new())
}

fn shows(source: &str, expected: &str) {
    assert_eq!(text(source).as_deref(), Ok(expected), "{source}");
}

fn fails(source: &str, kind: EvalErrorKind) {
    assert_eq!(text(source), Err(kind), "{source}");
}

fn parse_error_at(source: &str, offset: usize) {
    match Expression::parse(source) {
        Ok(expression) => panic!("{source} parsed as {expression:?}"),
        Err(error) => assert_eq!(error.offset, offset, "{source}: {}", error.message),
    }
}

/// The text of a value, as an owned string value.
fn owned_text(value: &Value<'_>) -> Result<Value<'static>, EvalError> {
    let mut out = String::new();
    value.to_text(&mut out)?;
    Ok(Value::String(out.into()))
}
