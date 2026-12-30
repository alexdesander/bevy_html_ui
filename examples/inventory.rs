//! A chest and a bag with drag and drop, stacks, tooltips and worn items.
//!
//! Drag items between the slots, or double-click one to send it to the other
//! side. The document is `examples/assets/inventory/inventory.html`. All rules
//! are in this file: the markup only says which slot was pressed.

use bevy::prelude::*;
use bevy_html_ui::{HtmlUiPlugin, OwnedValue, UiAction, UiDocument, UiPointer, UiSources};

/// What the document shows, as `pack`.
#[derive(Resource, Reflect)]
struct Pack {
    items: Vec<Item>,
    chest: Vec<Slot>,
    bag: Vec<Slot>,
    worn: Vec<Slot>,
    /// For each slot of `worn`, an item of the kind that goes there.
    fits: Vec<usize>,
    /// What the pointer drags.
    held: Slot,
    /// The slot under the pointer, for the tooltip.
    tip: Slot,
    /// How much better the item under the pointer is than the worn one.
    gain: i32,
    attack: i32,
    armor: i32,
}

/// A kind of item. Its icon is at the same index in `items.png`.
#[derive(Reflect)]
struct Item {
    name: String,
    kind: String,
    text: String,
    /// How many fit into one slot.
    stack: u32,
    attack: i32,
    armor: i32,
    worth: u32,
    /// `common`, `rare` or `epic`.
    rarity: String,
}

/// An item of [`Pack::items`] and how many there are. None is an empty slot.
#[derive(Reflect, Clone, Copy, Default, PartialEq)]
struct Slot {
    item: usize,
    count: u32,
}

/// The pointer in the window, as `pointer`.
#[derive(Resource, Reflect, Default, PartialEq, Clone)]
struct Pointer {
    x: f32,
    y: f32,
    /// Whether it is in the right half of the window, and in the lower one.
    right: bool,
    low: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Chest,
    Bag,
    Worn,
}

/// The slot that the drag began at, and the one under the pointer.
#[derive(Resource, Default)]
struct Hand {
    from: Option<(Place, usize)>,
    over: Option<(Place, usize)>,
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: "examples/assets".into(),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        .add_plugins(HtmlUiPlugin::default())
        .insert_resource(Pack::new())
        .init_resource::<Pointer>()
        .init_resource::<Hand>()
        .add_systems(Startup, setup)
        .add_systems(Update, (act, follow_pointer).chain())
        .run();
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.spawn((
        UiDocument::new(assets.load("inventory/inventory.html")),
        UiSources::new()
            .resource::<Pack>("pack")
            .resource::<Pointer>("pointer"),
    ));
}

/// Handles the `data-on-*` actions of the document.
fn act(mut actions: MessageReader<UiAction>, mut pack: ResMut<Pack>, mut hand: ResMut<Hand>) {
    for UiAction { action, .. } in actions.read() {
        let slot = match action.args.as_slice() {
            [OwnedValue::String(place), OwnedValue::Number(index)] => {
                let place = match place.as_str() {
                    "chest" => Place::Chest,
                    "bag" => Place::Bag,
                    _ => Place::Worn,
                };
                Some((place, index.value() as usize))
            }
            _ => None,
        };
        match (action.name.as_str(), slot) {
            ("grab", Some(slot)) if hand.from.is_none() => {
                pack.held = std::mem::take(pack.slot(slot));
                hand.from = Some(slot);
            }
            // A release that no slot took has none.
            ("drop", slot) => {
                if let Some(from) = hand.from.take() {
                    pack.drop(from, slot.unwrap_or(from));
                }
            }
            ("send", Some(slot)) => pack.send(slot),
            ("enter", slot) => hand.over = slot,
            ("leave", _) => hand.over = None,
            ("take", _) => (0..pack.chest.len()).for_each(|i| pack.send((Place::Chest, i))),
            ("sort", _) => pack.sort(),
            _ => {}
        }
        pack.look_at(hand.over);
    }
}

fn follow_pointer(pointer: Res<UiPointer>, window: Single<&Window>, mut shown: ResMut<Pointer>) {
    if let Some(position) = pointer.position {
        shown.set_if_neq(Pointer {
            x: position.x,
            y: position.y,
            right: position.x > window.width() / 2.0,
            low: position.y > window.height() / 2.0,
        });
    }
}

impl Pack {
    fn new() -> Pack {
        let filled = |size: usize, slots: &[(usize, usize, u32)]| {
            let mut all = vec![Slot::default(); size];
            for &(index, item, count) in slots {
                all[index] = Slot { item, count };
            }
            all
        };
        let mut pack = Pack {
            items: items(),
            chest: filled(
                16,
                &[
                    (1, 1, 1),
                    (2, 14, 2),
                    (4, 5, 4),
                    (7, 15, 64),
                    (9, 3, 1),
                    (10, 13, 1),
                    (12, 9, 7),
                    (15, 6, 2),
                ],
            ),
            bag: filled(
                20,
                &[
                    (0, 5, 3),
                    (1, 7, 2),
                    (3, 11, 9),
                    (6, 9, 5),
                    (7, 12, 1),
                    (12, 8, 4),
                    (14, 15, 31),
                    (18, 10, 2),
                ],
            ),
            worn: filled(4, &[(0, 0, 1), (1, 2, 1)]),
            fits: vec![0, 2, 3, 4],
            held: Slot::default(),
            tip: Slot::default(),
            gain: 0,
            attack: 0,
            armor: 0,
        };
        pack.look_at(None);
        pack
    }

    fn slot(&mut self, (place, index): (Place, usize)) -> &mut Slot {
        match place {
            Place::Chest => &mut self.chest[index],
            Place::Bag => &mut self.bag[index],
            Place::Worn => &mut self.worn[index],
        }
    }

    /// Whether `content` may lie in that slot.
    fn accepts(&self, (place, index): (Place, usize), content: Slot) -> bool {
        place != Place::Worn
            || content.count == 0
            || self.items[content.item].kind == self.items[self.fits[index]].kind
    }

    /// Puts what is held into the slot `to`. What does not fit goes back to
    /// `from`, and so does what was in the slot.
    fn drop(&mut self, from: (Place, usize), to: (Place, usize)) {
        let mut held = std::mem::take(&mut self.held);
        let there = *self.slot(to);
        if from == to || !self.accepts(to, held) || !self.accepts(from, there) {
            *self.slot(from) = held;
        } else if there.count > 0 && there.item == held.item {
            self.merge(&mut held, to);
            *self.slot(from) = held;
        } else {
            *self.slot(to) = held;
            *self.slot(from) = there;
        }
    }

    /// Moves as many of `source` to a slot with the same item as fit.
    fn merge(&mut self, source: &mut Slot, to: (Place, usize)) {
        let stack = self.items[source.item].stack;
        let target = self.slot(to);
        let moved = source.count.min(stack.saturating_sub(target.count));
        target.count += moved;
        source.count -= moved;
    }

    /// Sends the content of a slot to the other side.
    fn send(&mut self, from: (Place, usize)) {
        let content = *self.slot(from);
        let wearable = (0..self.worn.len())
            .map(|index| (Place::Worn, index))
            .find(|&to| self.accepts(to, content));
        match (from.0, wearable) {
            _ if content.count == 0 => {}
            (Place::Bag, Some(worn)) => {
                self.held = std::mem::take(self.slot(from));
                self.drop(from, worn);
            }
            (Place::Bag, None) => self.stow(from, Place::Chest),
            _ => self.stow(from, Place::Bag),
        }
    }

    /// Moves the content of a slot to `place`: first onto stacks of the same
    /// item, then into a free slot. What finds no room stays.
    fn stow(&mut self, from: (Place, usize), place: Place) {
        let mut content = std::mem::take(self.slot(from));
        let size = if place == Place::Bag {
            self.bag.len()
        } else {
            self.chest.len()
        };
        for to in (0..size).map(|index| (place, index)) {
            let there = *self.slot(to);
            if there.count > 0 && there.item == content.item {
                self.merge(&mut content, to);
            }
        }
        let free = (0..size)
            .map(|index| (place, index))
            .find(|&to| self.slot(to).count == 0);
        *self.slot(free.filter(|_| content.count > 0).unwrap_or(from)) = content;
    }

    fn sort(&mut self) {
        // Stowing a slot in its own bag fills up the stacks before it.
        for index in 0..self.bag.len() {
            if self.bag[index].count > 0 {
                self.stow((Place::Bag, index), Place::Bag);
            }
        }
        self.bag.sort_by_key(|slot| (slot.count == 0, slot.item));
    }

    /// Updates the tooltip for the slot under the pointer, and the sums.
    fn look_at(&mut self, over: Option<(Place, usize)>) {
        self.tip = over.map(|slot| *self.slot(slot)).unwrap_or_default();
        let score = |slot: &Slot| match slot.count {
            0 => 0,
            _ => self.items[slot.item].attack + self.items[slot.item].armor,
        };
        let kind = &self.items[self.tip.item].kind;
        let rival = self
            .fits
            .iter()
            .position(|&fit| self.items[fit].kind == *kind)
            .map_or(0, |index| score(&self.worn[index]));
        self.gain = score(&self.tip) - rival;
        let worn = || self.worn.iter().filter(|slot| slot.count > 0);
        self.attack = 1 + worn().map(|slot| self.items[slot.item].attack).sum::<i32>();
        self.armor = worn().map(|slot| self.items[slot.item].armor).sum();
    }
}

#[rustfmt::skip]
fn items() -> Vec<Item> {
    [
        // Name, kind, text, stack, attack, armor, worth, rarity
        ("Iron sword", "Weapon", "Plain, but well balanced.", 1, 6, 0, 40, "common"),
        ("Ember blade", "Weapon", "Still warm from the forge.", 1, 14, 0, 320, "epic"),
        ("Oak shield", "Shield", "Three arrows deep.", 1, 0, 5, 35, "common"),
        ("Knight's helm", "Helmet", "Dented on the left side.", 1, 0, 7, 90, "rare"),
        ("Sapphire ring", "Ring", "It hums near water.", 1, 3, 2, 210, "rare"),
        ("Healing potion", "Potion", "Restores 50 health.", 8, 0, 0, 25, "common"),
        ("Mana tonic", "Potion", "Restores 40 mana.", 8, 0, 0, 30, "common"),
        ("Bread", "Food", "Baked this morning.", 16, 0, 0, 3, "common"),
        ("Apple", "Food", "Restores 5 health.", 16, 0, 0, 2, "common"),
        ("Red cap", "Ingredient", "Do not eat it raw.", 16, 0, 0, 6, "common"),
        ("Trout", "Food", "Better when cooked.", 16, 0, 0, 5, "common"),
        ("Torch", "Tool", "Burns for ten minutes.", 16, 0, 0, 1, "common"),
        ("Cellar key", "Key", "Opens the cellar of the inn.", 1, 0, 0, 0, "rare"),
        ("Sealed letter", "Quest", "For the captain of the guard.", 1, 0, 0, 0, "rare"),
        ("Amethyst", "Gem", "Jewelers pay well for it.", 8, 0, 0, 150, "epic"),
        ("Coins", "Money", "Accepted everywhere.", 99, 0, 0, 1, "common"),
    ]
    .map(|(name, kind, text, stack, attack, armor, worth, rarity)| Item {
        name: name.into(),
        kind: kind.into(),
        text: text.into(),
        stack,
        attack,
        armor,
        worth,
        rarity: rarity.into(),
    })
    .into()
}
