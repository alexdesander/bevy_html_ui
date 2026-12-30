//! Tests of animations and transitions.
//!
//! - `documents.rs`: animations in documents, and their events
//! - `interpolation.rs`: the values between two values
//! - `models.rs`: random documents, keyframes and timings against simple
//!   models
//! - `limits.rs`: the number of animations, and extreme times
//! - `transitions.rs`: transitions in documents

mod documents;
mod interpolation;
mod limits;
mod models;
mod transitions;

use std::time::Duration;

use crate::{
    Clock, Document, Formatters, Sources, Viewport,
    css::{
        PropertyId, PropertyValue,
        values::{Length, LengthPercentage, LengthPercentageAuto},
    },
};

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

struct NoSources;

impl Sources for NoSources {
    fn revision(&self, _: &str) -> Option<u64> {
        None
    }

    fn value(&self, _: &str) -> Option<&dyn bevy_reflect::PartialReflect> {
        None
    }
}

fn at(document: &mut Document, ms: u64) {
    let time = Duration::from_millis(ms);
    document.set_clock(Clock {
        scene: time,
        real: time,
    });
}

fn number(document: &Document, id: &str, property: PropertyId) -> f32 {
    let node = document.dom().element_by_id(id).unwrap();
    match document.style(node).unwrap().get(&property) {
        PropertyValue::Number(value) => value,
        other => panic!("{other:?}"),
    }
}

fn width(document: &Document, id: &str) -> f32 {
    let node = document.dom().element_by_id(id).unwrap();
    match &document.style(node).unwrap().width {
        LengthPercentageAuto::LengthPercentage(LengthPercentage::Length(Length::Px(px))) => *px,
        other => panic!("{other:?}"),
    }
}

/// The motion events taken from `document`, as `kind target name elapsed`.
fn motion_events(document: &mut Document) -> Vec<String> {
    document.update_bindings(&NoSources, &Formatters::new());
    let events = document.take_events();
    let dom = document.dom();
    events
        .iter()
        .filter_map(|event| {
            let motion = event.info.motion.as_ref()?;
            let pseudo = motion.pseudo.map_or("", |pseudo| pseudo.as_str());
            Some(format!(
                "{} {}{pseudo} {} {}",
                event.kind.name(),
                dom.id(event.target).unwrap_or("?"),
                motion.name,
                motion.elapsed
            ))
        })
        .collect()
}
