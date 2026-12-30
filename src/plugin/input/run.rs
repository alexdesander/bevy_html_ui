//! The `input` system: it brings the state up to date with the documents and the
//! game, runs the steps, and then handles the messages of the game.

use super::{
    InputQueue, LOG_TARGET, Router, State, Step, UiNavigate, UiPanelCursor, clipboard,
    inject::InjectReader,
    pointer::{PointerStep, Spot},
    shown::{is_on_screen, shown_documents},
    steps::StepRunner,
    take_queues,
};
use crate::{
    Clipboard, Input,
    plugin::{HtmlUiPlugin, UiDocument, UiInstance, instance::with_document},
};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, Window};
use bevy_ecs::{message::MessageCursor, prelude::*};
use glam::Vec2;
use std::{collections::HashSet, mem};

/// What the system keeps for itself.
#[derive(Default)]
pub(super) struct Memory {
    navigate: MessageCursor<UiNavigate>,
    inject: InjectReader,
    /// The entities in [`UiPanelCursor`] that were reported not to be a panel.
    invalid_panels: HashSet<Entity>,
}

/// The primary window at the start of the system.
#[derive(Clone, Copy)]
pub(super) struct WindowInput {
    /// Whether the game has locked the cursor.
    pub cursor_locked: bool,
    /// Where the cursor is, in physical pixels.
    pub cursor: Option<Vec2>,
    /// The physical pixels per logical pixel. 1 without a window.
    pub scale: f32,
}

impl WindowInput {
    fn read(world: &mut World) -> Self {
        let window = world
            .query_filtered::<(&Window, &CursorOptions), With<PrimaryWindow>>()
            .single(world)
            .ok();
        let scale = window.map_or(1., |(window, _)| window.scale_factor());
        Self {
            cursor_locked: window
                .is_some_and(|(_, options)| options.grab_mode == CursorGrabMode::Locked),
            cursor: window
                .and_then(|(window, _)| window.cursor_position())
                .map(|position| position * scale),
            scale,
        }
    }
}

/// Hands the input of this frame to the documents, and writes what they send.
pub(super) fn input(world: &mut World, mut memory: Local<Memory>) {
    let mut steps = mem::take(&mut world.resource_mut::<InputQueue>().0);
    world.resource_scope(|world, mut state: Mut<State>| {
        clipboard::with(world, |world, clipboard| {
            run(world, clipboard, &mut state, &mut memory, &mut steps);
        });
    });
    // The list is empty. This keeps its memory for the next frame.
    world.resource_mut::<InputQueue>().0 = steps;
}

fn run(
    world: &mut World,
    clipboard: &mut dyn Clipboard,
    state: &mut State,
    memory: &mut Memory,
    steps: &mut Vec<Step>,
) {
    state.begin_frame();
    let settings = *world.resource::<HtmlUiPlugin>();
    let window = WindowInput::read(world);
    let shown = shown_documents(world);
    let mut router = Router {
        world,
        clipboard,
        state,
        shown: &shown,
    };
    router.drop_hidden_documents();
    router.adopt_key_focus();
    router.prepare_documents(&settings);
    let declared = router.declared_panel(&mut memory.invalid_panels);
    let old_panel = router.state.panel;
    router.set_panel(declared);
    router.note_focus();

    if window.cursor_locked {
        router.cancel();
    } else if old_panel != router.state.panel
        && !steps
            .iter()
            .any(|step| matches!(step, Step::Move(_) | Step::Touch(_)))
    {
        router.follow_panel();
    }
    StepRunner {
        router: &mut router,
        settings,
        window,
        declared,
        clicked: false,
        move_waits: false,
    }
    .run_all(steps);

    router.navigate(&mut memory.navigate);
    router.note_focus();
    router.update_keyboard_capture();
    router.update_pointer_capture();
    router.inject(&mut memory.inject, settings.keyboard_navigation);
    for shown in &shown {
        take_queues(router.world, shown.entity);
    }
}

impl Router<'_> {
    /// Ends the input to documents that were hidden or despawned, and to those
    /// that moved between the screen and a panel.
    fn drop_hidden_documents(&mut self) {
        for entity in mem::take(&mut self.state.shown) {
            if self.is_shown(entity) {
                continue;
            }
            with_document(self.world, entity, |document, sources, formatters| {
                document.handle(Input::Blur, sources, formatters, self.clipboard);
                document.blur();
            });
        }
        self.state.shown = self.shown.iter().map(|shown| shown.entity).collect();
        self.state
            .injected
            .retain(|&entity, _| self.world.get::<UiInstance>(entity).is_some());

        // A point on the screen means nothing on a panel, and the other way round.
        if let Some(holder) = self.state.holder()
            && self.is_shown(holder)
        {
            let was_panel = self.state.panel.is_some_and(|spot| spot.document == holder);
            if was_panel == is_on_screen(self.world, holder) {
                self.send(holder, Input::Blur);
                self.state.owner = None;
                self.state.pressed = None;
            }
        }
        if let Some(owner) = self.state.owner_entity()
            && !self.is_shown(owner)
        {
            self.state.owner = None;
        }
        if !self
            .state
            .pressed
            .is_some_and(|pressed| self.is_shown(pressed))
        {
            self.state.pressed = None;
            if !self.state.outside {
                self.state.held.clear();
                self.state.touch = None;
            }
        }
    }

    /// Gives the documents the settings that input depends on.
    fn prepare_documents(&mut self, settings: &HtmlUiPlugin) {
        let modifiers = self.state.keys.held();
        for shown in self.shown {
            if let Some(mut instance) = self.world.get_mut::<UiInstance>(shown.entity) {
                let instance = instance.bypass_change_detection();
                instance.set_pass_through(shown.on_screen);
                instance.set_modifiers(modifiers);
                instance.set_smooth_scrolling(settings.smooth_scrolling);
            }
        }
    }

    /// What the game declared in [`UiPanelCursor`], if it is a shown panel. Warns
    /// once about each entity that is no panel; `warned` has the known ones.
    fn declared_panel(&self, warned: &mut HashSet<Entity>) -> Option<Spot> {
        let (entity, point) = self.world.resource::<UiPanelCursor>().0?;
        let is_panel = self
            .world
            .get::<UiDocument>(entity)
            .is_some_and(UiDocument::is_panel);
        if !is_panel {
            if warned.insert(entity) {
                tracing::warn!(target: LOG_TARGET, "UiPanelCursor: {entity} is not a panel");
            }
            return None;
        }
        (self.is_shown(entity) && point.is_finite()).then_some(Spot {
            document: entity,
            point,
        })
    }

    /// Takes over the declared panel. While a press holds a panel, only a new
    /// point on this one counts.
    fn set_panel(&mut self, declared: Option<Spot>) {
        let held = self
            .state
            .pressed
            .filter(|&pressed| !is_on_screen(self.world, pressed));
        self.state.panel = match held {
            Some(held) => declared
                .filter(|spot| spot.document == held)
                .or(self.state.panel),
            None => declared,
        };
    }

    /// Moves the pointer to a panel that moved under it, unless something else
    /// has the pointer.
    fn follow_panel(&mut self) {
        if self.state.touch.is_some() || self.state.outside {
            return;
        }
        let position = self.state.position;
        let on_screen = self
            .target(position)
            .is_some_and(|target| is_on_screen(self.world, target.document));
        if !on_screen {
            self.route(position, PointerStep::Move);
        }
    }

    /// Hands the [`UiNavigate`] messages to the document with key focus.
    fn navigate(&mut self, messages: &mut MessageCursor<UiNavigate>) {
        let actions: Vec<UiNavigate> = messages
            .read(self.world.resource::<Messages<UiNavigate>>())
            .copied()
            .collect();
        if let Some(entity) = self.state.key
            && !actions.is_empty()
        {
            with_document(self.world, entity, |document, sources, formatters| {
                for UiNavigate(nav) in actions {
                    document.handle(Input::Navigate(nav), sources, formatters, self.clipboard);
                }
            });
        }
    }
}
