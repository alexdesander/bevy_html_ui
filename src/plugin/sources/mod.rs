//! The data that bindings use: [`UiSources`] gives names to resources and
//! components of the game, and [`UiFormatters`] holds the formatters.
//!
//! A source is a pair of functions, one that reads the data from the world and
//! one that changes it. `WorldSources` hands them to the bindings of a
//! [`Document`](crate::Document), and `apply_writes` applies what two-way
//! bindings write.

#[cfg(all(test, not(target_arch = "wasm32")))]
pub(super) mod tests;

use super::UiInstance;
use crate::{Formatters, Sources, Write, WriteError, WriteErrorKind, revision::next_revision};
use bevy_ecs::{component::ComponentMutability, prelude::*};
use bevy_reflect::{PartialReflect, Reflect};
use std::ops::{Deref, DerefMut};

/// The named sources that the bindings of the document on this entity use,
/// such as `player` in `{{player.health}}`.
///
/// A source is a resource, or a component of one entity, of any type that
/// derives `Reflect`. With
/// `UiSources::new().resource::<Score>("score").component::<Health>("player", player)`
/// beside the [`UiDocument`](super::UiDocument), its bindings can read
/// `{{score.points}}` and `{{player.health}}`.
///
/// # Reading
///
/// A source reads as null if its resource, entity or component does not exist.
/// The same goes for a name that is not listed here. The first binding that
/// finds a source missing logs it. It is logged again only if the source existed
/// in between.
///
/// Bindings are evaluated again when the change tick of the data moves, and when
/// a name is set again or removed here. A write through `Mut` that changes
/// nothing costs this evaluation, but no work in the document.
///
/// # Writing
///
/// Two-way bindings (`data-value`, `data-checked`) write the values of controls
/// into these sources in [`HtmlUiSystems::Input`](super::HtmlUiSystems::Input).
/// Change detection sees each write that changes the data, and no other. A write
/// that fails is logged once per binding and kind of failure.
#[derive(Component, Default)]
pub struct UiSources {
    entries: Vec<Entry>,
}

struct Entry {
    name: Box<str>,
    /// The entity of a component. It has no meaning for other sources.
    entity: Entity,
    read: Read,
    write: WriteFn,
    /// Another number for each time a name is set.
    serial: u64,
}

/// Reads the value of a source, and the tick of its last change.
pub type Read = for<'w> fn(&'w World, Entity) -> Option<(&'w dyn PartialReflect, u32)>;

/// Hands the value of a source to a function that changes it, through `Mut`.
pub type WriteFn = fn(&mut World, Entity, &mut dyn FnMut(&mut dyn PartialReflect));

impl UiSources {
    /// No sources.
    pub fn new() -> Self {
        Self::default()
    }

    /// With the resource `T` as the source `name`.
    pub fn resource<T: Resource + Reflect>(mut self, name: &str) -> Self {
        self.insert_resource::<T>(name);
        self
    }

    /// With the component `T` of `entity` as the source `name`.
    pub fn component<T: Component + Reflect>(mut self, name: &str, entity: Entity) -> Self {
        self.insert_component::<T>(name, entity);
        self
    }

    /// With the source `name` for data that is no whole resource or component,
    /// such as a field of one.
    ///
    /// `read` gives the data and the change tick of what holds it. `write` must
    /// change the data through `Mut`, so that this tick moves.
    pub fn part(mut self, name: &str, read: Read, write: WriteFn) -> Self {
        self.insert(name, Entity::PLACEHOLDER, read, write);
        self
    }

    /// Sets the source `name` to the resource `T`.
    pub fn insert_resource<T: Resource + Reflect>(&mut self, name: &str) {
        self.insert(
            name,
            Entity::PLACEHOLDER,
            read_resource::<T>,
            write_resource::<T>,
        );
    }

    /// Sets the source `name` to the component `T` of `entity`.
    pub fn insert_component<T: Component + Reflect>(&mut self, name: &str, entity: Entity) {
        self.insert(name, entity, read_component::<T>, write_component::<T>);
    }

    /// Removes the source `name`. It then reads as null.
    pub fn remove(&mut self, name: &str) {
        self.entries.retain(|entry| &*entry.name != name);
    }

    fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| &*entry.name == name)
    }

    fn insert(&mut self, name: &str, entity: Entity, read: Read, write: WriteFn) {
        let entry = Entry {
            name: name.into(),
            entity,
            read,
            write,
            serial: next_revision(),
        };
        match self.entries.iter_mut().find(|entry| &*entry.name == name) {
            Some(known) => *known = entry,
            None => self.entries.push(entry),
        }
    }
}

fn read_resource<T: Resource + Reflect>(
    world: &World,
    _: Entity,
) -> Option<(&dyn PartialReflect, u32)> {
    let ticks = world.get_resource_change_ticks::<T>()?;
    let value: &dyn PartialReflect = world.get_resource::<T>()?;
    Some((value, ticks.changed.get()))
}

fn read_component<T: Component + Reflect>(
    world: &World,
    entity: Entity,
) -> Option<(&dyn PartialReflect, u32)> {
    let entity = world.get_entity(entity).ok()?;
    let ticks = entity.get_change_ticks::<T>()?;
    let value: &dyn PartialReflect = entity.get::<T>()?;
    Some((value, ticks.changed.get()))
}

fn write_resource<T: Resource + Reflect>(
    world: &mut World,
    _: Entity,
    change: &mut dyn FnMut(&mut dyn PartialReflect),
) {
    if !<T::Mutability as ComponentMutability>::MUTABLE {
        // Bevy changes an immutable value by replacing it, which runs its hooks.
        let _ = world.modify_resource(|value: &mut T| change(value));
        return;
    }
    // SAFETY: `world` is borrowed exclusively and `T` is mutable, as
    // `World::get_resource_mut` asks.
    let value = unsafe {
        world
            .as_unsafe_world_cell()
            .get_resource_mut_assume_mutable::<T>()
    };
    if let Some(mut value) = value {
        change(&mut *value);
    }
}

fn write_component<T: Component + Reflect>(
    world: &mut World,
    entity: Entity,
    change: &mut dyn FnMut(&mut dyn PartialReflect),
) {
    if !<T::Mutability as ComponentMutability>::MUTABLE {
        let _ = world.modify_component(entity, |value: &mut T| change(value));
        return;
    }
    let cell = world.as_unsafe_world_cell();
    // SAFETY: `world` is borrowed exclusively and `T` is mutable, as
    // `World::get_mut` asks.
    let value = unsafe {
        cell.get_entity(entity)
            .ok()
            .and_then(|entity| entity.get_mut_assume_mutable::<T>())
    };
    if let Some(mut value) = value {
        change(&mut *value);
    }
}

/// Applies the writes that the two-way bindings of the document on `entity`
/// queued, and reports each result to the document.
///
/// A write that would change nothing does not touch the data, so its change
/// tick stays.
pub(super) fn apply_writes(world: &mut World, entity: Entity) {
    let Some(mut instance) = world.get_mut::<UiInstance>(entity) else {
        return;
    };
    let writes = instance.bypass_change_detection().take_writes();
    for write in writes {
        let result = apply_write(world, entity, &write);
        if let Some(mut instance) = world.get_mut::<UiInstance>(entity) {
            instance
                .bypass_change_detection()
                .report_write(&write, result);
        }
    }
}

fn apply_write(world: &mut World, document: Entity, write: &Write) -> Result<(), WriteError> {
    let missing = || WriteError {
        kind: WriteErrorKind::NoSource,
        message: format!("the source `{}` has no value", write.source()),
    };
    let entry = world
        .get::<UiSources>(document)
        .and_then(|sources| sources.get(write.source()))
        .ok_or_else(missing)?;
    let (entity, read, change) = (entry.entity, entry.read, entry.write);
    let (value, _) = read(world, entity).ok_or_else(missing)?;
    let changes = write.check(value)?;
    if !changes {
        return Ok(());
    }
    let mut result = Err(missing());
    change(world, entity, &mut |value| result = write.apply(value));
    result
}

/// The sources of one document, read from the world.
pub(super) struct WorldSources<'w> {
    pub(super) world: &'w World,
    /// `None` if the document has no [`UiSources`].
    pub(super) sources: Option<&'w UiSources>,
}

impl WorldSources<'_> {
    /// The entry of the source `name`, with its value and the tick of its last
    /// change.
    fn read(&self, name: &str) -> Option<(&Entry, &dyn PartialReflect, u32)> {
        let entry = self.sources?.get(name)?;
        let (value, tick) = (entry.read)(self.world, entry.entity)?;
        Some((entry, value, tick))
    }
}

impl Sources for WorldSources<'_> {
    fn revision(&self, name: &str) -> Option<u64> {
        // The serial makes the revision change when the name is set again, also
        // to data with the same tick.
        let (entry, _, tick) = self.read(name)?;
        Some((entry.serial << 32) | u64::from(tick))
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        self.read(name).map(|(_, value, _)| value)
    }
}

/// The formatters that bindings can call, as in `{{hp | format(1)}}`.
///
/// [`HtmlUiPlugin`](super::HtmlUiPlugin) inserts it with the built-in
/// formatters. The game registers its own here.
#[derive(Resource, Default)]
pub struct UiFormatters(pub Formatters);

impl Deref for UiFormatters {
    type Target = Formatters;

    fn deref(&self) -> &Formatters {
        &self.0
    }
}

impl DerefMut for UiFormatters {
    fn deref_mut(&mut self) -> &mut Formatters {
        &mut self.0
    }
}
