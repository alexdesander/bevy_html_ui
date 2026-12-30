//! Touch: taps, pans and the fingers that count.
//!
//! | File | What it tests |
//! | --- | --- |
//! | `taps` | taps, and fingers that press at once |
//! | `pans` | pans: which container scrolls, and how far |
//! | `random` | random fingers, compared with a model |

mod pans;
mod random;
mod taps;

use super::support::*;
use crate::EventKind;
use bevy::{app::App, input::touch::TouchPhase};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// Writes a message of the finger `id`.
fn finger(app: &mut App, id: u64, phase: TouchPhase, x: f32, y: f32) {
    let window = window_id(app);
    send(app, touch_input(window, id, phase, Vec2::new(x, y)));
}

/// The kinds of the events since the last call, only those of presses and moves.
fn kinds(app: &mut App) -> Vec<EventKind> {
    seen(app)
        .events
        .into_iter()
        .map(|(_, kind, _)| kind)
        .filter(|kind| {
            matches!(
                kind,
                EventKind::PointerMove
                    | EventKind::PointerDown
                    | EventKind::PointerUp
                    | EventKind::Click
            )
        })
        .collect()
}

/// The style of a page that scrolls, with a button of 120 by 60 px.
const SCROLL: &str =
    "html{overflow:auto}body{margin:0;height:1000px}button{width:120px;height:60px}";

/// The style of a page that does not scroll: the button `ok` at the top, and
/// below it the list `list`, which scrolls the button `row`.
const LIST: &str = "body{margin:0} button{margin:0;border:0;padding:0}
     #ok{position:absolute;left:0;top:0;width:100px;height:100px}
     #list{position:absolute;left:0;top:150px;width:200px;height:150px;overflow:auto}
     #row{display:block;width:150px;height:1000px}";

/// The body of a page with the list of [`LIST`].
const ROW: &str = "<div id=list><button id=row>row</button></div>";

/// How far down the list of [`LIST`] is scrolled, in CSS px.
fn list_offset(app: &App, document: Entity) -> f32 {
    instance(app, document)
        .scroll_offset(element(app, document, "list"))
        .unwrap()
        .1
}
