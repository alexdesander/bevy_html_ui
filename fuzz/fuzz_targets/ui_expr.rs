//! Binding expressions and templates parse and evaluate without a panic,
//! whatever they are.
//!
//! An input is the source of an expression and of a template, as UTF-8 with
//! invalid sequences replaced. The offset of an error is a character boundary
//! in the source. What parses is evaluated with the data of a game and a
//! formatter. The texts of values and templates keep their limit, and a
//! template that fails leaves its output as it was.
//!
//! To seed the corpus, from the repository root:
//!
//! ```sh
//! mkdir -p fuzz/corpus/ui_expr
//! printf "p.hp / p.max * 100 | round | format(1)" > fuzz/corpus/ui_expr/arithmetic.txt
//! printf "p.items[1].name + ' x' + p.items[p.slots[0] - 4].count | upper" > fuzz/corpus/ui_expr/paths.txt
//! printf "p.state == 'Dead' ? p.effect.damage : p.stats['str'] > 3 && !p.target || p.names[20] | twice(2, 'a')" > fuzz/corpus/ui_expr/logic.txt
//! printf "HP {{ p.hp }}/{{p.max}} {{ p.position.0 | clamp(0, 1) }} {{ '}}' + p.tags | len }}" > fuzz/corpus/ui_expr/template.txt
//! ```

#![no_main]

use std::{collections::HashMap, sync::LazyLock};

use bevy_html_ui::{
    Expression, Formatters, Number, Scope, Template, Value,
    limits::{MAX_BOUND_TEXT_BYTES, MAX_EXPRESSION_BYTES},
};
use bevy_reflect::Reflect;
use libfuzzer_sys::fuzz_target;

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
struct Player {
    hp: i32,
    max: u64,
    speed: f32,
    ratio: f64,
    name: String,
    title: &'static str,
    alive: bool,
    position: Position,
    items: Vec<Item>,
    tags: Vec<String>,
    slots: [u8; 3],
    stats: HashMap<String, i64>,
    names: HashMap<u32, String>,
    state: State,
    effect: Effect,
    other: Effect,
    target: Option<Item>,
    nothing: Option<f64>,
    big: i128,
}

static PLAYER: LazyLock<Player> = LazyLock::new(|| Player {
    hp: 15,
    max: u64::MAX,
    speed: 0.1,
    ratio: f64::NAN,
    name: "Ann".into(),
    title: "Captain",
    alive: true,
    position: Position(1.5, f32::INFINITY),
    items: vec![
        Item {
            name: "Sword".into(),
            count: 1,
        },
        Item {
            name: "x".repeat(MAX_BOUND_TEXT_BYTES / 2 + 1),
            count: 3,
        },
    ],
    tags: Vec::new(),
    slots: [4, 5, 6],
    stats: HashMap::from([("str".to_owned(), 12), ("dex".to_owned(), i64::MIN)]),
    names: HashMap::from([(1, "one".to_owned()), (20, "twenty".to_owned())]),
    state: State::Dead,
    effect: Effect::Burning {
        damage: 2.5,
        turns: 3,
    },
    other: Effect::Frozen(4),
    target: None,
    nothing: None,
    big: i128::MAX,
});

static FORMATTERS: LazyLock<Formatters> = LazyLock::new(|| {
    let mut formatters = Formatters::new();
    // Repeats the text of the piped value as often as the first argument says.
    formatters.insert("twice", |values| {
        let mut text = String::new();
        values[0]
            .to_text(&mut text)
            .map_err(|error| error.message)?;
        let times = match values.get(1) {
            Some(Value::Number(number)) => number.value().clamp(0.0, 4.0) as usize,
            _ => 2,
        };
        Ok(Value::String(text.repeat(times).into()))
    });
    formatters
});

/// The names that expressions read.
struct Root;

impl Scope<'static> for Root {
    fn get(&self, name: &str) -> Option<Value<'static>> {
        match name {
            "p" => Some(Value::from_reflect(&*PLAYER)),
            "n" => Some(Value::Number(Number::from_f64(2.5))),
            "s" => Some(Value::String("ab".into())),
            "z" => Some(Value::Null),
            _ => None,
        }
    }
}

fn check_offset(source: &str, offset: usize) {
    assert!(
        offset <= source.len() && source.is_char_boundary(offset),
        "{offset}"
    );
}

fuzz_target!(|bytes: &[u8]| {
    let source = String::from_utf8_lossy(bytes);
    check_expression(&source);
    check_template(&source);
});

fn check_expression(source: &str) {
    match Expression::parse(source) {
        Ok(expression) => {
            assert!(source.len() <= MAX_EXPRESSION_BYTES);
            let _ = expression.names().count();
            if let Ok(value) = expression.evaluate(&Root, &FORMATTERS, None) {
                let _ = value.truthy();
                if let Some(items) = value.list() {
                    assert_eq!(Some(items.count()), value.len());
                }
                let mut text = String::new();
                if value.to_text(&mut text).is_ok() {
                    assert!(text.len() <= MAX_BOUND_TEXT_BYTES);
                } else {
                    assert!(text.is_empty());
                }
            }
        }
        Err(error) => check_offset(source, error.offset),
    }
}

fn check_template(source: &str) {
    match Template::parse(source) {
        Ok(Some(template)) => {
            for (offset, expression) in template.expressions() {
                check_offset(source, offset);
                let _ = expression.names().count();
            }
            let mut out = String::from("kept");
            match template.render(&Root, &FORMATTERS, &mut out, None) {
                Ok(()) => assert!(out.len() - 4 <= MAX_BOUND_TEXT_BYTES),
                Err(_) => assert_eq!(out, "kept"),
            }
        }
        Ok(None) => assert!(!source.contains("{{")),
        Err(error) => check_offset(source, error.offset),
    }
}
