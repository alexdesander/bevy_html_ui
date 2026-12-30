//! The HUD of a game: its document and its data.

use std::sync::Arc;

use bevy_reflect::{PartialReflect, Reflect};

use super::VIEWPORT;
use crate::{
    Document, ImageBase, Location, Sources,
    css::{SheetEntry, Stylesheet},
    html,
};

/// The document of the HUD, before its bindings run and before its first
/// update.
pub(crate) fn hud_document() -> Document {
    let body = hud_body();
    let source = format!(
        "<!DOCTYPE html>\n<html><head><title>Benchmark</title></head><body>{body}</body></html>"
    );
    let parsed = html::parse(&source).unwrap();
    assert_eq!(parsed.warnings, Vec::new());
    let (sheet, diagnostics) = Stylesheet::parse(HUD_CSS, Location::START);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes)
        .with_binding_locations(parsed.binding_locations);
    document.set_sheets(vec![SheetEntry {
        sheet: Arc::new(sheet),
        conditions: Vec::new(),
        base: ImageBase::Document,
    }]);
    document.set_viewport(VIEWPORT);
    document
}

/// The stylesheet of the HUD. No panel fades.
const HUD_CSS: &str = "body { margin: 0; font: 12px/1.25 Ahem; color: #e8e8e8 }\n\
    .panel { position: absolute; padding: 6px; background: #1a2230; border: 1px solid #456; border-radius: 4px }\n\
    .tl { left: 8px; top: 8px; width: 260px } .tr { right: 8px; top: 8px; width: 220px }\n\
    .bl { left: 8px; bottom: 8px; width: 260px } .br { right: 8px; bottom: 8px; width: 220px }\n\
    .tc { left: 290px; top: 8px; width: 200px } .title { margin: 0 0 4px; color: #fd0 }\n\
    .row { display: flex; gap: 6px; align-items: center; margin: 2px 0 }\n\
    .label { width: 72px } .value { flex: 1; text-align: right } .grow { flex: 1 }\n\
    .bar { height: 8px; background: #333; border-radius: 2px } .fill { height: 100%; width: 60%; background: #c33 }\n\
    .shield .fill { background: #39f } .stamina .fill { background: #3c6 } .member .fill { background: #6c6 }\n\
    .buff { display: block; width: 16px; height: 16px; background: #a6f; border-radius: 3px }\n\
    .warn { color: #fc0 } .elite { border-color: #fd0 } .empty { color: #f44 } .down { color: #777 }\n\
    .check { display: block; width: 10px; height: 10px; border: 1px solid #ccc } .done .check { background: #6c6 }\n\
    .map { position: absolute; right: 8px; top: 140px; width: 160px; height: 160px; background: #223; border-radius: 8px }\n\
    .coords { position: absolute; left: 0; right: 0; bottom: 4px; text-align: center }\n\
    .dot { position: absolute; width: 4px; height: 4px; background: #fff }\n\
    .slots { position: absolute; left: 280px; bottom: 8px; display: flex; gap: 4px }\n\
    .key { width: 20px; height: 20px; padding: 2px; background: #333; border: 1px solid #666 }\n\
    .cross { position: absolute; left: 392px; top: 292px; width: 16px; height: 16px }\n\
    .cross i { display: block; width: 4px; height: 4px; margin: 0 6px; background: #fff }";

/// The body of the HUD: about 150 elements with 30 bindings.
///
/// Ten bindings read the source `live`: nine show numbers in texts or as the
/// width of a bar, and one toggles a class.
fn hud_body() -> String {
    [
        player_panel(),
        score_panel(),
        minimap(),
        weapon_panel(),
        party_panel(),
        quest_panel(),
        ability_bar(),
        String::from("<div class=\"cross\"><i></i><i></i><i></i><i></i></div>"),
    ]
    .concat()
}

/// A flex row with a label and `value`, which is HTML.
fn row(label: &str, value: &str) -> String {
    format!("<div class=\"row\"><span class=\"label\">{label}</span>{value}</div>")
}

fn value(text: &str) -> String {
    format!("<span class=\"value\">{text}</span>")
}

/// A flex row with a label, a bar and a value. `fill` is the attribute that
/// sets the width of the bar.
fn bar_row(class: &str, label: &str, fill: &str, value: &str) -> String {
    format!(
        "<div class=\"row {class}\"><span class=\"label\">{label}</span>\
         <div class=\"bar grow\"><div class=\"fill\" {fill}></div></div>\
         <span class=\"value\">{value}</span></div>"
    )
}

/// 9 bindings, 4 of them live.
fn player_panel() -> String {
    [
        "<div class=\"panel tl\" data-class-elite=\"hud.level >= 10\">",
        "<div class=\"row\"><span class=\"name\">{{hud.name}}</span>\
         <span class=\"value\">Lv {{hud.level}}</span></div>",
        &bar_row(
            "health",
            "HP",
            "data-style-width=\"live.health + '%'\"",
            "{{live.health}}",
        ),
        &bar_row(
            "shield",
            "Shield",
            "style=\"width: 70%\"",
            "{{live.shield}}",
        ),
        &bar_row(
            "stamina",
            "Stamina",
            "style=\"width: 40%\"",
            "{{live.stamina}}",
        ),
        &row("Gold", &value("{{hud.gold}}")),
        "<div class=\"row buffs\"><i class=\"buff\" data-show=\"hud.hasted\"></i>",
        &"<i class=\"buff\"></i>".repeat(7),
        "</div></div>",
    ]
    .concat()
}

/// 5 bindings, 4 of them live.
fn score_panel() -> String {
    [
        "<div class=\"panel tr\">",
        &row("Score", &value("{{live.score}}")),
        &row(
            "Time",
            "<span class=\"value\" data-class-warn=\"live.frame % 2 == 1\">{{live.seconds}}</span>",
        ),
        &row("FPS", &value("{{live.fps}}")),
        &row("Zone", &value("{{hud.zone}}")),
        "</div>",
    ]
    .concat()
}

/// 1 binding, which is live.
fn minimap() -> String {
    let mut map =
        String::from("<div class=\"map\"><span class=\"coords\">X {{live.x}} Y {{live.y}}</span>");
    for dot in 0..30 {
        map.push_str(&format!(
            "<b class=\"dot\" style=\"left: {}px; top: {}px\"></b>",
            dot * 37 % 150 + 4,
            dot * 53 % 140 + 16
        ));
    }
    map + "</div>"
}

/// 4 bindings, 1 of them live.
fn weapon_panel() -> String {
    [
        "<div class=\"panel br\" data-class-empty=\"hud.magazine == 0\">",
        &row("{{hud.weapon}}", &value("{{live.ammo}} / {{hud.magazine}}")),
        &row("Grenades", &value("{{hud.grenades}}")),
        "</div>",
    ]
    .concat()
}

/// 6 bindings: 1 in the heading, the loop over the 5 members, and 4 in the
/// element that it repeats.
fn party_panel() -> String {
    [
        "<div class=\"panel bl\">",
        &row("Party", &value("{{hud.party}}")),
        "<div class=\"row member\" data-for=\"member, index : party\" \
         data-class-down=\"member.hp == 0\"><span class=\"slot\">{{index + 1}}</span>\
         <span class=\"name\">{{member.name}}</span>\
         <div class=\"bar grow\"><div class=\"fill\"></div></div>\
         <span class=\"value\">{{member.hp}}</span></div>",
        "</div>",
    ]
    .concat()
}

/// 5 bindings.
fn quest_panel() -> String {
    let mut panel = String::from("<div class=\"panel tc\"><p class=\"title\">{{hud.quest}}</p>");
    for objective in 0..2 {
        panel.push_str(&format!(
            "<div class=\"row objective\" data-class-done=\"hud.done > {objective}\">\
             <i class=\"check\"></i><span>{{{{hud.objectives[{objective}]}}}}</span></div>"
        ));
    }
    panel + "</div>"
}

fn ability_bar() -> String {
    let mut bar = String::from("<div class=\"slots\">");
    for key in 1..=10 {
        bar.push_str(&format!(
            "<div class=\"key\"><span>{}</span></div>",
            key % 10
        ));
    }
    bar + "</div>"
}

/// The values that change in every frame.
#[derive(Reflect, Default)]
struct Live {
    frame: f64,
    health: f64,
    shield: f64,
    stamina: f64,
    ammo: f64,
    score: f64,
    seconds: f64,
    fps: f64,
    x: f64,
    y: f64,
}

/// The values that stay.
#[derive(Reflect)]
struct Player {
    name: String,
    level: f64,
    gold: f64,
    hasted: bool,
    zone: String,
    weapon: String,
    magazine: f64,
    grenades: f64,
    party: String,
    quest: String,
    done: f64,
    objectives: Vec<String>,
}

/// One entry of the HUD's party list.
#[derive(Reflect)]
struct Member {
    name: String,
    hp: f64,
}

/// The data of the HUD: the source `live`, which [`advance`](Self::advance)
/// changes, and the sources `hud` and `party`, which stay.
pub(crate) struct HudSources {
    live: Live,
    hud: Player,
    party: Vec<Member>,
    frame: u64,
}

impl HudSources {
    /// The data of the first frame.
    pub(crate) fn new() -> HudSources {
        let text = |text: &str| text.to_owned();
        let mut sources = HudSources {
            live: Live::default(),
            hud: Player {
                name: text("Wanderer"),
                level: 12.0,
                gold: 4810.0,
                hasted: true,
                zone: text("Old Harbor"),
                weapon: text("Carbine"),
                magazine: 30.0,
                grenades: 3.0,
                party: text("Gulls"),
                quest: text("Light the beacons"),
                done: 1.0,
                objectives: vec![text("North beacon"), text("South beacon")],
            },
            party: ["Ash", "Brin", "Cole", "Dara", "Eno"]
                .iter()
                .enumerate()
                .map(|(index, name)| Member {
                    name: text(name),
                    hp: (index * 20) as f64,
                })
                .collect(),
            frame: 0,
        };
        sources.advance();
        sources
    }

    /// Goes to the next frame. Every value of `live` changes.
    pub(crate) fn advance(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.live = Live {
            frame: frame as f64,
            health: (25 + frame % 60) as f64,
            shield: (frame * 3 % 100) as f64,
            stamina: (100 - frame % 100) as f64,
            ammo: (30 - frame % 30) as f64,
            score: (1000 + frame * 10) as f64,
            seconds: frame as f64 * 0.25,
            fps: (58 + frame % 5) as f64,
            x: (100 + frame % 37) as f64,
            y: (200 - frame % 41) as f64,
        };
    }
}

impl Sources for HudSources {
    fn revision(&self, name: &str) -> Option<u64> {
        match name {
            "live" => Some(self.frame),
            "hud" | "party" => Some(0),
            _ => None,
        }
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        match name {
            "live" => Some(&self.live),
            "hud" => Some(&self.hud),
            "party" => Some(&self.party),
            _ => None,
        }
    }
}
