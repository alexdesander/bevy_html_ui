//! The list of matching rules on the overlay's card.

use super::UiInstance;
use crate::{Document, FontEnv, Fonts, NodeId, Viewport, dump};
use bevy_ecs::prelude::*;

/// How many rules are at most on the card.
const MAX_RULES: usize = 12;

/// How many declarations of a rule are at most on the card.
const MAX_DECLARATIONS: usize = 3;

/// The rules that match an element.
#[derive(PartialEq)]
pub(super) struct Rules {
    /// The first rules, each as a text.
    texts: Vec<String>,
    /// How many match in total.
    total: usize,
}

impl Rules {
    pub(super) fn of(document: &UiInstance, node: NodeId) -> Self {
        let matched = document.count_matched_rules(node, None);
        let texts = matched
            .rules
            .into_iter()
            .take(MAX_RULES)
            .map(|mut rule| {
                let shortened = rule.declarations.len() > MAX_DECLARATIONS;
                rule.declarations.truncate(MAX_DECLARATIONS);
                let mut text = dump::format_rules(&[rule], 1, |index| document.sheet_path(index));
                if shortened {
                    text.push_str("  | …\n");
                }
                text
            })
            .collect();
        Self {
            texts,
            total: matched.total,
        }
    }
}

/// What the list on the card depends on.
pub(super) struct Card {
    pub rules: Rules,
    /// The viewport of the overlay.
    pub viewport: Viewport,
    /// [`Fonts::generation`].
    pub fonts: u64,
}

impl Card {
    /// Fills the list of `overlay` with as many rules as fit on the card, and
    /// says below how many are left.
    pub(super) fn show(&self, world: &mut World, overlay: Entity) {
        let mut instance = world.get_mut::<UiInstance>(overlay).unwrap();
        let dom = instance.bypass_change_detection().dom_mut();
        let list = dom.element_by_id("list").unwrap();
        let more = dom.element_by_id("more").unwrap();
        dom.set_text_content(list, "").unwrap();
        for rule in &self.rules.texts {
            let row = dom.create_element("div").unwrap();
            dom.set_text_content(row, rule).unwrap();
            dom.append_child(list, row).unwrap();
        }
        // Only a layout with the game's fonts tells how high the rules are. The
        // line about the rules that are left takes part in it.
        dom.set_text_content(more, "and 1 more\n").unwrap();
        let shown = world.resource_scope(|world, mut fonts: Mut<Fonts>| {
            let mut instance = world.get_mut::<UiInstance>(overlay).unwrap();
            let document = instance.bypass_change_detection();
            document.set_viewport(self.viewport);
            let (fonts, _, default_family, languages) = fonts.parts();
            document.update_layout(&mut FontEnv {
                fonts,
                default_family,
                languages,
                layout: &mut parley::LayoutContext::new(),
                generation: self.fonts,
            });
            fitting_rules(document, list, more, self.rules.total)
        });
        let mut instance = world.get_mut::<UiInstance>(overlay).unwrap();
        let dom = instance.bypass_change_detection().dom_mut();
        for _ in shown..self.rules.texts.len() {
            dom.remove(dom.last_child(list).unwrap());
        }
        let footer = if shown < self.rules.total {
            format!("and {} more\n", self.rules.total - shown)
        } else {
            String::new()
        };
        dom.set_text_content(more, &footer).unwrap();
    }
}

/// How many rows of `list` fit on the card, of `total` rules.
///
/// If a rule is left out, the line `more` needs room too.
fn fitting_rules(document: &Document, list: NodeId, more: NodeId, total: usize) -> usize {
    let panel = document.dom().element_by_id("panel").unwrap();
    let Some(model) = document.box_model(panel, None) else {
        return 0;
    };
    let Some(fragment) = model.fragments.first() else {
        return 0;
    };
    let content = fragment.content;
    let bottom = content.y + content.height;
    let Some(footer) = document.border_box(more) else {
        return 0;
    };
    document
        .dom()
        .children(list)
        .enumerate()
        .take_while(|&(index, row)| {
            let Some(rect) = document.border_box(row) else {
                return false;
            };
            let reserve = if index + 1 == total {
                0.
            } else {
                footer.height
            };
            rect.y + rect.height + reserve <= bottom
        })
        .count()
}
