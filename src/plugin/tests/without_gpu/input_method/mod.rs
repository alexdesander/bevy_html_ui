//! Text input through an input method (IME).
//!
//! | File | What it tests |
//! | --- | --- |
//! | `fields` | which field owns the input method, and the area that it is told |
//! | `composition` | compositions, commits and keys, in their order |
//! | `interruptions` | a composition that is cut off, and the late commits that follow |
//! | `game` | the game's own text input beside the UI's |

mod composition;
mod fields;
mod game;
mod interruptions;

use super::support::*;
use crate::{
    EventKind, Formatters, Input, MemoryClipboard, NodeId, Sources,
    plugin::input::{TextTarget, text_input::Settings},
};
use bevy::{
    app::App,
    input::{
        ButtonState,
        keyboard::{Key, KeyCode},
    },
    window::Ime,
};
use bevy_ecs::prelude::*;
use bevy_reflect::PartialReflect;
use glam::Vec2;

/// Tells one input of the UI from the next: the document, the field and a count.
type ImeInputId = (Entity, NodeId, u64);

/// The input that is on.
fn active(app: &App) -> Option<ImeInputId> {
    app.world().resource::<Settings>().active
}

/// The field that gets the text, and what the input method is told about it.
fn text_target(app: &App) -> &TextTarget {
    app.world().resource::<TextTarget>()
}

/// The document whose field gets the text.
fn owner(app: &App) -> Option<Entity> {
    app.world().get_resource::<TextTarget>().map(|t| t.document)
}

/// Writes the final text of the input method.
fn commit(app: &mut App, value: &str) {
    let window = window_id(app);
    send(
        app,
        Ime::Commit {
            window,
            value: value.into(),
        },
    );
}

/// Writes the text that the user still composes, with the selection in it.
fn preedit(app: &mut App, value: &str, cursor: Option<(usize, usize)>) {
    let window = window_id(app);
    send(
        app,
        Ime::Preedit {
            window,
            value: value.into(),
            cursor,
        },
    );
}

/// Presses a key, without a release.
fn press(app: &mut App, code: KeyCode, logical: Key) {
    let text = match &logical {
        Key::Character(c) => Some(c.to_string()),
        Key::Enter => Some("\r".into()),
        _ => None,
    };
    keyboard(app, code, logical, text.as_deref(), ButtonState::Pressed);
}

/// Where the input method shows its window, in pixels of the target.
#[derive(Debug, PartialEq)]
struct ImeArea {
    position: Vec2,
    size: Vec2,
}

/// The area that the input method is told.
fn caret(app: &App) -> ImeArea {
    let rect = text_target(app).rect;
    ImeArea {
        position: Vec2::new(rect.x, rect.y),
        size: Vec2::new(rect.width, rect.height),
    }
}

/// The body of a page with the fields `a`, which has the focus, and `b`.
const FIELDS: &str = "<div id=p><input id=a autofocus></div><input id=b>";

/// The style of [`FIELDS`]: each field is 100 by 32 px, below the last.
const CSS: &str = "body { margin: 0 } input { display: block; width: 100px; height: 32px; border: 0; padding: 0; font: 16px Ahem }";

/// An app with [`FIELDS`] in a window with the focus, so the input is on.
fn fields() -> (App, Entity) {
    let mut app = app(true);
    let entity = spawn(&mut app, 0, CSS, FIELDS);
    window_focus(&mut app, true);
    frame(&mut app);
    assert_eq!(owner(&app), Some(entity));
    assert!(active(&app).is_some());
    (app, entity)
}

/// Opens the composition "ab" in the focused field.
fn compose(app: &mut App) -> ImeInputId {
    preedit(app, "ab", Some((2, 2)));
    frame(app);
    seen(app);
    active(app).unwrap()
}

/// How many compositions ended since the last call.
fn ends(app: &mut App) -> usize {
    let events = seen(app).events;
    events
        .iter()
        .filter(|event| event.1 == EventKind::CompositionEnd)
        .count()
}

/// The input that is on after each of the next `count` frames.
fn inputs(app: &mut App, count: usize) -> Vec<Option<ImeInputId>> {
    let after = |_| {
        frame(app);
        active(app)
    };
    (0..count).map(after).collect()
}

/// Lets the game open a composition in the field `a` of a document without key
/// focus, and end it by setting the value.
fn interrupt_unfocused(app: &mut App, entity: Entity) {
    struct NoSources;
    impl Sources for NoSources {
        fn revision(&self, _: &str) -> Option<u64> {
            None
        }
        fn value(&self, _: &str) -> Option<&dyn PartialReflect> {
            None
        }
    }

    let node = element(app, entity, "a");
    let mut instance = instance_mut(app, entity);
    assert!(instance.focus(node));
    instance.handle(
        Input::Preedit {
            text: "own".into(),
            cursor: None,
        },
        &NoSources,
        &Formatters::new(),
        &mut MemoryClipboard::default(),
    );
    assert!(instance.ime_field().unwrap().composing);
    assert!(instance.dom_mut().set_value(node, "set"));
}
