//! Patched encodings of documents whose bound data changes.

use super::*;
use crate::test_support::{Random, TestFonts, bound_source};

#[derive(bevy_reflect::Reflect, Clone, Default)]
struct Entry {
    name: String,
    value: f32,
    on: bool,
    tags: Vec<String>,
}

#[derive(bevy_reflect::Reflect, Clone, Default)]
struct Hud {
    hp: i32,
    max: i32,
    name: String,
    show: bool,
    color: String,
    angle: f32,
    entries: Vec<Entry>,
}

/// The source `hud`, which can be missing, and its revision.
struct HudSource(Option<Hud>, u64);

impl crate::Sources for HudSource {
    fn revision(&self, _: &str) -> Option<u64> {
        self.0.as_ref().map(|_| self.1)
    }

    fn value(&self, _: &str) -> Option<&dyn bevy_reflect::PartialReflect> {
        self.0
            .as_ref()
            .map(|hud| hud as &dyn bevy_reflect::PartialReflect)
    }
}

/// Makes a document, applies its bindings, and lays it out and paints it.
fn bound(css: &str, body: &str, hud: &HudSource, fonts: &mut TestFonts) -> Document {
    let source = format!("<!DOCTYPE html>\n<html><head></head><body>{body}</body></html>");
    let mut document = bound_source(&source);
    document.update_bindings(hud, &crate::Formatters::new());
    document.set_sheets(vec![crate::test_support::sheet(css)]);
    document.set_viewport(Viewport {
        width: 300.0,
        height: 400.0,
        scale: 1.0,
    });
    document.update(&mut fonts.env());
    document
}

fn random_entry(random: &mut Random) -> Entry {
    Entry {
        name: random.pick(&["", "a", "bb b", "ccc"]).into(),
        value: random.below(40) as f32 * 1.5,
        on: random.below(2) == 0,
        tags: (0..random.below(3)).map(|i| format!("t{i}")).collect(),
    }
}

/// Changes the data at random. Returns what it did.
fn change_hud(random: &mut Random, source: &mut HudSource) -> String {
    source.1 += 1;
    if random.below(12) == 0 {
        return match source.0.take() {
            Some(_) => "removed".into(),
            None => {
                source.0 = Some(Hud::default());
                "returned".into()
            }
        };
    }
    let Some(hud) = source.0.as_mut() else {
        return "touched while missing".into();
    };
    match random.below(12) {
        0 => hud.hp = random.below(120) as i32 - 10,
        1 => hud.max = random.below(3) as i32 * 50,
        2 => hud.name = random.pick(&["", "Ann", "Bo bo bo bo bo", "x"]).into(),
        3 => hud.show = !hud.show,
        4 => hud.color = random.pick(&["red", "rgb(0, 9, 0)", "nope", ""]).into(),
        5 => hud.angle = random.below(4) as f32 * 7.5,
        6 => hud.entries.push(random_entry(random)),
        7 => {
            hud.entries.pop();
        }
        8 => {
            let count = hud.entries.len();
            let entry = random_entry(random);
            if let Some(old) = hud.entries.get_mut(random.below(count)) {
                match random.below(3) {
                    0 => old.value = entry.value,
                    1 => old.on = !old.on,
                    _ => old.tags = entry.tags,
                }
            }
        }
        9 => hud.entries.reverse(),
        10 => {
            let count = random.below(40);
            hud.entries.resize_with(count, || random_entry(random));
        }
        _ => {}
    }
    format!(
        "{:?}",
        (hud.hp, hud.max, &hud.name, hud.show, hud.entries.len())
    )
}

/// Changes a text, a class or the tree from Rust, which a game can do beside
/// its bindings. Returns what it did.
fn change_from_rust(random: &mut Random, document: &mut Document) -> String {
    let dom = document.dom_mut();
    let Some(body) = dom.body() else {
        return "no body".into();
    };
    let nodes: Vec<_> = dom.descendants(body).skip(1).collect();
    if nodes.is_empty() {
        return "nothing to change".into();
    }
    let node = nodes[random.below(nodes.len())];
    match random.below(4) {
        0 if dom.text(node).is_some() => {
            dom.set_text(node, "rust").unwrap();
            "text set from Rust".into()
        }
        1 if dom.tag(node).is_some() => {
            dom.add_class(node, "hot").unwrap();
            "class added from Rust".into()
        }
        2 => {
            dom.remove(node);
            "node removed from Rust".into()
        }
        _ => {
            let parent = dom.parent(node).unwrap();
            dom.append_child(parent, node).unwrap();
            "node moved from Rust".into()
        }
    }
}

/// The styles of [`PARTS`].
const CSS: &str = "body { margin: 0; font: 10px Ahem } p { margin: 0 } \
               .row { display: flex; height: 12px } .bar { background: rgb(0, 200, 0); height: 6px } \
               .t { height: 20px } .c { overflow: hidden; border-radius: 3px; height: 14px } \
               .g { opacity: 0.5 } .hot { color: rgb(200, 0, 0); background: blue } \
               .on { border: 1px solid red } li { display: block } i { padding-left: 2px }";

/// Elements whose bindings read the data. Each document has a few of them.
const PARTS: [&str; 10] = [
    "<div class=\"row\"><div class=\"bar\" data-style-width=\"hud.hp / hud.max * 100 + 'px'\"></div><span>{{hud.hp}}/{{hud.max}}</span></div>",
    "<div class=\"t\" data-style-transform=\"'rotate(' + hud.angle + 'deg)'\"><p>{{hud.name}}</p></div>",
    "<div class=\"c\"><p data-class-hot=\"hud.hp < 20\">{{hud.name | upper}} {{hud.hp}}</p></div>",
    "<div class=\"g\"><p>{{hud.hp}}</p></div>",
    "<ul><li data-for=\"e, i : hud.entries\" data-if=\"e.on || i % 2 == 0\" data-class-on=\"e.on\"><b>{{i}}</b> {{e.name}} <i data-for=\"t : e.tags\">{{t}}</i></li></ul>",
    "<div data-show=\"hud.show\" data-style-background-color=\"hud.color\"><p>x {{hud.color}}</p></div>",
    "<p data-if=\"hud.show\" title=\"{{hud.name}}\">{{hud.hp * 1.5 | format(1)}}</p>",
    "<div class=\"row\"><span data-for=\"e : hud.entries\" data-style-width=\"e.value + 'px'\" data-class-hot=\"e.on\">{{e.name}}</span></div>",
    "<div class=\"c\" data-style-width=\"hud.hp + 'px'\"><p data-style-color=\"hud.color\">{{hud.name}}</p></div>",
    "<p data-style-border-top=\"hud.hp % 3 + 'px solid'\" data-style-background-color=\"hud.color\">{{hud.hp}}</p>",
];

#[test]
fn random_data_changes_through_bindings_paint_and_encode_what_whole_builds_do() {
    let mut patched = 0;
    for seed in 0..150 {
        let mut random = Random::new(seed);
        let mut fonts = TestFonts::ahem();
        let body: String = (0..2 + random.below(5))
            .map(|_| PARTS[random.below(PARTS.len())])
            .collect();
        let mut source = HudSource(
            Some(Hud {
                hp: 50,
                max: 100,
                name: "Ann".into(),
                show: true,
                color: "red".into(),
                angle: 0.0,
                entries: vec![random_entry(&mut random)],
            }),
            1,
        );
        let mut document = bound(CSS, &body, &source, &mut fonts);
        let mut glyphs = GlyphCache::default();
        let mut encoded = encode(&document, &mut glyphs, true, &any_image);
        let mut log = Vec::new();
        let mut rust_changed = false;
        for _ in 0..12 {
            for _ in 0..1 + random.below(2) {
                log.push(change_hud(&mut random, &mut source));
            }
            if random.below(8) == 0 {
                log.push(change_from_rust(&mut random, &mut document));
                rust_changed = true;
            }
            document.update_bindings(&source, &crate::Formatters::new());
            document.update(&mut fonts.env());
            let fail = |error: String| format!("seed {seed}: {body}\nafter {log:?}\n{error}");
            let list = document.display_list();
            if !list.same_content(&document.whole_display_list()) {
                panic!(
                    "{}",
                    fail("the display list differs from a whole build".into())
                );
            }
            // A fresh build has other node and box ids, so this compares dumps.
            // After a change from Rust they can differ, because the change
            // stays until the bound value changes.
            let fresh = bound(CSS, &body, &source, &mut fonts);
            let (found, expected) = (
                crate::dump::display_list(&document),
                crate::dump::display_list(&fresh),
            );
            if !rust_changed && found != expected {
                panic!(
                    "{}",
                    fail(format!(
                        "the display list differs from a fresh build:\n{found}\n---\n{expected}"
                    ))
                );
            }
            if patch(&mut encoded, &document, &mut glyphs, true, &any_image) {
                patched += 1;
            } else {
                encoded = encode(&document, &mut glyphs, true, &any_image);
            }
            let whole = encode(&document, &mut glyphs, true, &any_image);
            if encoded != whole {
                panic!("{}", fail(differences(&encoded, &whole)));
            }
        }
    }
    assert!(patched > 120, "only {patched} updates were patched");
}
