//! Brings a document to the state in which Chromium took the picture of a
//! case.

use std::time::Duration;

use super::ui_common::{InputStep, Key as RecordedKey, KeyName, input_steps};
use crate::{
    Button, Clock, ControlKind, Document, FontEnv, Formatters, Input, Key, KeyInput,
    MemoryClipboard, NodeId, ScrollbarPart, Sources, css::SelectorList,
};

/// Takes the steps `lines` of the `.input` file of the case `name`.
///
/// A picture needs only the state after the steps, so most of them are not
/// given as input. For example, a `wheel` step scrolls the container directly.
/// The cases with recorded events test input. An error names a step that has
/// no replay here.
pub(in crate::render) fn replay(
    name: &str,
    lines: &[String],
    document: &mut Document,
    fonts: &mut FontEnv,
) -> Result<(), String> {
    let mut replay = Replay {
        document,
        hovered_scrollbar: None,
        clock: Duration::ZERO,
    };
    let steps = input_steps(lines).map_err(|error| format!("{name}: {error}"))?;
    for step in steps {
        replay
            .step(&step)
            .map_err(|error| format!("{name}: {error}"))?;
        replay.document.update(fonts);
    }
    Ok(())
}

struct Replay<'a> {
    document: &'a mut Document,
    /// The scroll container whose scrollbar the pointer is over.
    hovered_scrollbar: Option<NodeId>,
    /// The time since the start.
    clock: Duration,
}

impl Replay<'_> {
    fn step(&mut self, step: &InputStep) -> Result<(), String> {
        let no_replay = || format!("`{step}` has no picture replay");
        match step {
            InputStep::Scroll { selector, x, y } => {
                let node = self.find(selector)?;
                self.document.scroll_to(node, *x, *y);
            }
            InputStep::Wheel { x, y, dx, dy } => self.wheel([*x, *y], [*dx, *dy])?,
            InputStep::Move { x, y } => self.move_to(*x, *y),
            InputStep::Down { x, y, count, .. } => self.input(Input::PointerDown {
                x: *x,
                y: *y,
                button: Button::Primary,
                clicks: u8::try_from(*count).unwrap_or(u8::MAX),
            }),
            InputStep::Focus(selector) => {
                let node = self.find(selector)?;
                self.document.focus(node);
            }
            InputStep::Select {
                selector,
                start,
                end,
            } => {
                let node = self.find(selector)?;
                self.document
                    .set_selection_range(node, *start as usize, *end as usize);
            }
            InputStep::Type(text) => self.input(Input::Text(text.into())),
            InputStep::Key(key) => self.press(*key).ok_or_else(no_replay)?,
            InputStep::Class {
                selector,
                add,
                remove,
            } => self.change_classes(selector, add, remove)?,
            InputStep::Value { selector, text } => {
                let node = self.find(selector)?;
                self.document.dom_mut().set_value(node, text);
            }
            InputStep::Wait(ms) => self.wait(*ms),
            _ => return Err(no_replay()),
        }
        Ok(())
    }

    /// The first element that `selector` matches.
    fn find(&self, selector: &str) -> Result<NodeId, String> {
        let dom = self.document.dom();
        SelectorList::parse(selector)
            .ok()
            .and_then(|list| dom.query_selector(dom.root(), &list))
            .ok_or_else(|| format!("nothing matches `{selector}`"))
    }

    /// Gives input to the document.
    fn input(&mut self, input: Input) {
        let clipboard = &mut MemoryClipboard::default();
        self.document
            .handle(input, &NoSources, &Formatters::new(), clipboard);
    }

    /// Scrolls the innermost scroll container at a point.
    fn wheel(&mut self, [x, y]: [f32; 2], [dx, dy]: [f32; 2]) -> Result<(), String> {
        let document = &mut *self.document;
        let dom = document.dom();
        let hit = document.hit_test(x, y);
        let scroller = std::iter::successors(hit, |&node| dom.parent(node))
            .find(|&node| document.scroll_range(node).is_some())
            .ok_or_else(|| format!("nothing scrolls at {x} {y}"))?;
        document.scroll_by(scroller, dx, dy);
        Ok(())
    }

    /// Moves the pointer. Only sliders and scrollbars show that it is over
    /// them.
    fn move_to(&mut self, x: f32, y: f32) {
        let over_slider = self
            .document
            .hit_test(x, y)
            .is_some_and(|node| self.document.dom().control_kind(node) == Some(ControlKind::Range));
        if over_slider {
            self.input(Input::PointerMove { x, y });
            return;
        }
        if let Some(node) = self.hovered_scrollbar.take() {
            self.document
                .set_scrollbar_part(node, ScrollbarPart::default());
        }
        if let Some((node, hit)) = self.document.scrollbar_at(x, y) {
            let part = ScrollbarPart {
                hover: Some(hit),
                active: None,
            };
            self.document.set_scrollbar_part(node, part);
            self.hovered_scrollbar = Some(node);
        }
    }

    /// Presses and releases an editing key. `None` if the key has no replay.
    fn press(&mut self, key: RecordedKey) -> Option<()> {
        if key.ctrl || key.alt || key.shift {
            return None;
        }
        let pressed_key = match key.name {
            KeyName::Home => Key::Home,
            KeyName::End => Key::End,
            KeyName::ArrowLeft => Key::ArrowLeft,
            KeyName::ArrowRight => Key::ArrowRight,
            KeyName::Backspace => Key::Backspace,
            KeyName::Delete => Key::Delete,
            KeyName::Enter => Key::Enter,
            _ => return None,
        };
        for pressed in [true, false] {
            self.input(Input::Key(KeyInput {
                key: pressed_key.clone(),
                code: key.name.name().into(),
                pressed,
                repeat: false,
                modifiers: Default::default(),
            }));
        }
        Some(())
    }

    fn change_classes(
        &mut self,
        selector: &str,
        add: &[String],
        remove: &[String],
    ) -> Result<(), String> {
        let node = self.find(selector)?;
        let add = add.iter().map(|class| (class, true));
        let remove = remove.iter().map(|class| (class, false));
        for (class, on) in add.chain(remove) {
            self.document
                .dom_mut()
                .toggle_class(node, class, on)
                .map_err(|error| format!("`{class}`: {error}"))?;
        }
        Ok(())
    }

    fn wait(&mut self, milliseconds: f32) {
        self.clock += Duration::from_secs_f64(f64::from(milliseconds) / 1000.0);
        self.document.set_clock(Clock {
            scene: self.clock,
            real: self.clock,
        });
    }
}

/// Sources that hold nothing.
struct NoSources;

impl Sources for NoSources {
    fn revision(&self, _: &str) -> Option<u64> {
        None
    }

    fn value(&self, _: &str) -> Option<&dyn bevy_reflect::PartialReflect> {
        None
    }
}
