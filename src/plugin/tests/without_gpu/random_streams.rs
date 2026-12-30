//! Random presses and keys, cut into frames in different ways.

use super::support::*;
use crate::{EventKind, UiCapture, test_support::Random};
use bevy::{
    app::App,
    input::{
        ButtonState,
        keyboard::{Key, KeyCode},
        mouse::MouseButton,
    },
};
use bevy_ecs::prelude::*;

/// One message of the window.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// The mouse moves to this y.
    Move(f32),
    Button(MouseButton, ButtonState),
    Key(KeyCode, &'static str, ButtonState),
}

/// The keys of the random steps.
const KEYS: [(KeyCode, &str); 9] = [
    (KeyCode::KeyX, "x"),
    (KeyCode::KeyY, "y"),
    (KeyCode::Space, " "),
    (KeyCode::Tab, "Tab"),
    (KeyCode::Backspace, "Backspace"),
    (KeyCode::ArrowLeft, "ArrowLeft"),
    (KeyCode::ArrowRight, "ArrowRight"),
    (KeyCode::Enter, "Enter"),
    (KeyCode::ShiftLeft, "Shift"),
];

/// What a stream of steps left behind. In each pair the top document is first.
#[derive(Debug, PartialEq)]
struct Outcome {
    /// The events and the ids of their elements. It leaves out the moves, which a
    /// frame merges, and what follows from them.
    events: [Vec<(EventKind, String)>; 2],
    /// The ids of the focused elements.
    focused: [Option<String>; 2],
    /// The values of the text fields `a` and `c`.
    texts: [Option<String>; 2],
    /// Whether the checkbox `d` is checked.
    checked: bool,
    /// Whether the document with key focus is the top one.
    top_has_keys: Option<bool>,
    capture: UiCapture,
}

/// Two screen documents whose controls lie in one column, each row 30 px high.
fn column(app: &mut App) -> [Entity; 2] {
    let css = "body { margin: 0 } input, button { position: absolute; left: 0; margin: 0; \
               border: 0; padding: 0; width: 300px; height: 30px; font: 10px Ahem }";
    let top = r#"<input id="a"><button id="b" style="top: 30px">b</button>"#;
    let bottom =
        r#"<input id="c" style="top: 60px"><input id="d" type="checkbox" style="top: 90px">"#;
    [spawn(app, 1, css, top), spawn(app, 0, css, bottom)]
}

/// The y of a random row of [`column`], or below the last one.
fn random_row(random: &mut Random) -> f32 {
    15. + 30. * random.below(5) as f32
}

/// Draws 60 times a move, a press, a release or a key.
fn random_steps(random: &mut Random) -> Vec<Step> {
    let mut steps = vec![Step::Move(15.)];
    let mut side = 6.;
    let mut held: Vec<MouseButton> = Vec::new();
    let mut down: Vec<usize> = Vec::new();
    for _ in 0..60 {
        match random.below(6) {
            0 | 1 => steps.push(Step::Move(random_row(random))),
            2 | 3 => {
                let button = [MouseButton::Left, MouseButton::Right][random.below(5) / 4];
                let state = if held.contains(&button) {
                    held.retain(|&other| other != button);
                    ButtonState::Released
                } else {
                    held.push(button);
                    // Never where the last press was, so that no click counts double.
                    side = -side;
                    steps.push(Step::Move(random_row(random) + side));
                    ButtonState::Pressed
                };
                steps.push(Step::Button(button, state));
            }
            // Text typed during a press would be selected by a drag that the frame merges.
            _ if held.contains(&MouseButton::Left) => {}
            _ => {
                let index = random.below(KEYS.len());
                let (code, name) = KEYS[index];
                let state = if down.contains(&index) {
                    down.retain(|&other| other != index);
                    ButtonState::Released
                } else {
                    down.push(index);
                    ButtonState::Pressed
                };
                steps.push(Step::Key(code, name, state));
            }
        }
    }
    // After a release over another document, the next move settles who has the pointer.
    steps.push(Step::Move(20.));
    steps
}

/// Writes the message of a step.
fn send_step(app: &mut App, step: Step) {
    let window = window_id(app);
    match step {
        Step::Move(y) => move_to(app, 1., y),
        Step::Button(button, state) => send(app, mouse_button(window, button, state)),
        Step::Key(code, name, state) => {
            let (logical, text) = match name {
                "Tab" => (Key::Tab, None),
                "Backspace" => (Key::Backspace, None),
                "ArrowLeft" => (Key::ArrowLeft, None),
                "ArrowRight" => (Key::ArrowRight, None),
                "Enter" => (Key::Enter, Some("\r")),
                "Shift" => (Key::Shift, None),
                text => (Key::Character(text.into()), Some(text)),
            };
            let text = text.filter(|_| state.is_pressed());
            keyboard(app, code, logical, text, state);
        }
    }
}

/// Runs two frames and looks at what happened since the start.
///
/// It takes two, because the blur of a document that loses key focus comes a
/// frame later.
fn outcome(app: &mut App, documents: [Entity; 2]) -> Outcome {
    frames(app, 2);
    let events = seen(app).events;
    let name = |document, node| {
        let dom = instance(app, document).dom();
        let id = dom.attribute(node, "id").or(dom.tag(node));
        id.unwrap_or_default().to_string()
    };
    let events_of = |document| {
        events
            .iter()
            .filter(|event| event.0 == document)
            .filter(|event| {
                !matches!(
                    event.1,
                    EventKind::PointerMove
                        | EventKind::PointerOver
                        | EventKind::PointerOut
                        | EventKind::PointerEnter
                        | EventKind::PointerLeave
                )
            })
            .map(|event| (event.1, name(document, event.2)))
            .collect::<Vec<_>>()
    };
    let [top, bottom] = documents;
    let checkbox = element(app, bottom, "d");
    Outcome {
        events: documents.map(events_of),
        focused: documents.map(|document| Some(name(document, focused(app, document)?))),
        texts: [value(app, top, "a"), value(app, bottom, "c")],
        checked: instance(app, bottom).dom().checked(checkbox),
        top_has_keys: key_focus(app).map(|document| document == top),
        capture: capture(app),
    }
}

#[test]
fn presses_and_keys_give_the_same_result_however_the_frames_cut_the_stream() {
    let mut clicks = 0;
    for seed in 0..24 {
        let mut random = Random::new(seed);
        let steps = random_steps(&mut random);
        // Runs the steps, with a frame after each one where `cut` says so.
        let run = |cut: &mut dyn FnMut() -> bool| {
            let mut app = app(true);
            let documents = column(&mut app);
            frame(&mut app);
            for &step in &steps {
                send_step(&mut app, step);
                if cut() {
                    frame(&mut app);
                }
            }
            outcome(&mut app, documents)
        };
        let single = run(&mut || true);
        clicks += single
            .events
            .iter()
            .flatten()
            .filter(|event| event.0 == EventKind::Click)
            .count();
        let cut = run(&mut || random.below(4) == 0);
        assert_eq!(cut, single, "seed {seed}, random frames: {steps:?}");
        assert_eq!(
            run(&mut || false),
            single,
            "seed {seed}, one frame: {steps:?}"
        );
    }
    assert!(clicks > 50, "{clicks}");
}
