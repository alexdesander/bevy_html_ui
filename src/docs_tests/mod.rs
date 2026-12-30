//! Checks the documentation against the code.
//!
//! - `tables`: the tables of the reference pages list exactly what the code
//!   supports.
//! - `examples`: the examples of the README and the guide do what the pages
//!   say. The Rust code of the pages is compiled as doctests, see `lib.rs`.
//! - `fixture`: the fixture document, which the headless guide links to, loads
//!   and updates as it should.

mod examples;
mod fixture;
mod tables;

use std::sync::atomic::{AtomicU64, Ordering};

use bevy_reflect::{PartialReflect, Reflect};

use crate::{Sources, css::values::Color};

/// A file of the repository, as text.
macro_rules! page {
    ($path:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $path))
    };
}
use page;

/// The accent color of the fixture document and of the headless guide.
const ACCENT: Color = Color::Rgba {
    r: 0xf0,
    g: 0x8c,
    b: 0x28,
    a: 255,
};

/// Sources with a name for each value.
///
/// [`set`](Self::set) gives all of them a new revision, which no other `Named`
/// had before.
#[derive(Default)]
struct Named {
    values: Vec<(&'static str, Box<dyn PartialReflect>)>,
    revision: u64,
}

impl Named {
    fn set(&mut self, name: &'static str, value: impl PartialReflect) {
        self.values.retain(|(known, _)| *known != name);
        self.values.push((name, Box::new(value)));
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.revision = NEXT.fetch_add(1, Ordering::Relaxed);
    }
}

impl Sources for Named {
    fn revision(&self, name: &str) -> Option<u64> {
        self.value(name).map(|_| self.revision)
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        let found = self.values.iter().find(|(known, _)| *known == name);
        found.map(|(_, value)| &**value)
    }
}

/// The `Clock` that the headless guide and the fixture document read.
#[derive(Reflect, Default)]
struct Clock {
    seconds: u64,
    fade: f32,
    log: Vec<String>,
    cheers: i64,
    quests: Vec<String>,
    chosen: i64,
    fades: u64,
}
