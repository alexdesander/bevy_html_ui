//! What controls paint and how large they are.

use super::*;
use crate::{
    Document, dump,
    paint::Item,
    test_support::{LayOut, new_document},
};

#[test]
fn webkit_appearance_is_an_alias_and_accent_color_inherits() {
    let mut document = new_document(
        "div { -webkit-appearance: none; accent-color: red } #b { appearance: menulist-button }",
        "<div id=a><span id=s></span></div><div id=b></div>",
        VIEWPORT,
    );
    document.update_styles();
    let style = |name: &str| {
        document
            .style(document.dom().element_by_id(name).unwrap())
            .unwrap()
    };
    use crate::css::values::{Appearance, Color};
    assert_eq!(style("a").rare.appearance, Appearance::None);
    assert_eq!(style("b").rare.appearance, Appearance::MenulistButton);
    let red = Some(Color::Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    });
    assert_eq!(style("s").accent_color, red);
}

#[test]
fn accent_color_currentcolor_inherits_as_the_keyword() {
    let mut document = new_document(
        "#a { color: rgb(200, 0, 0); accent-color: currentcolor } #b { color: rgb(0, 0, 200) } \
         #c { color: rgb(0, 150, 0); accent-color: inherit } #d { color: inherit } \
         #e { accent-color: rgb(1, 2, 3) }",
        "<div id=a><div id=b><span id=d></span></div><div id=c></div><div id=e></div></div>",
        VIEWPORT,
    );
    document.update_styles();
    let accent = |name: &str| {
        let style = document
            .style(document.dom().element_by_id(name).unwrap())
            .unwrap();
        (style.accent_color, style.color)
    };
    for name in ["a", "b", "c", "d"] {
        let (accent, color) = accent(name);
        assert_eq!(accent, Some(color), "{name}");
    }
    assert_eq!(accent("b").1, accent("d").1);
    let (e, _) = accent("e");
    assert_eq!(
        e,
        Some(crate::css::values::Color::Rgba {
            r: 1,
            g: 2,
            b: 3,
            a: 255
        })
    );
}

/// The fills of `node`'s box in the display list, as colors.
fn fills(document: &Document, node: NodeId) -> Vec<[u8; 4]> {
    document
        .display_list()
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Fill {
                node: owner, color, ..
            } if owner.node() == node => Some(*color),
            _ => None,
        })
        .collect()
}

fn borders(document: &Document, node: NodeId) -> usize {
    document
        .display_list()
        .items
        .iter()
        .filter(|item| matches!(item, Item::Border { node: owner, .. } if owner.node() == node))
        .count()
}

const SURFACE: [u8; 4] = [0x2b, 0x2d, 0x31, 255];

const ACCENT: [u8; 4] = [0x4c, 0x8d, 0xff, 255];

#[test]
fn the_default_look_paints_each_control_in_the_palette_and_the_accent_color() {
    let mut document = new_document(
        "#e { accent-color: rgb(200, 0, 0) }",
        "<button id=a>b</button><input id=b type=checkbox><input id=c type=checkbox checked>\
         <input id=d type=radio checked><input id=e type=checkbox checked>\
         <progress id=f value=0.5></progress><progress id=g></progress><input id=h type=range>\
         <select id=i><option>x</option></select><input id=j><input id=k type=checkbox>",
        VIEWPORT,
    );
    let k = document.dom().element_by_id("k").unwrap();
    document.dom_mut().set_indeterminate(k, true);
    document.paint();
    let dom = document.dom();
    let node = |name: &str| dom.element_by_id(name).unwrap();
    let white = [255, 255, 255, 255];
    assert_eq!(fills(&document, node("a")), [SURFACE]);
    assert_eq!(borders(&document, node("a")), 1);
    assert_eq!(fills(&document, node("b")), [SURFACE]);
    assert_eq!(fills(&document, node("c")), [ACCENT, white]);
    assert_eq!(fills(&document, node("d")), [SURFACE, ACCENT]);
    assert_eq!(fills(&document, node("e")), [[200, 0, 0, 255], white]);
    assert_eq!(fills(&document, node("f")), [SURFACE, ACCENT]);
    assert_eq!(fills(&document, node("g")), [SURFACE, ACCENT]);
    assert_eq!(fills(&document, node("h"))[..2], [SURFACE, ACCENT]);
    assert_eq!(fills(&document, node("i"))[0], SURFACE);
    assert!(fills(&document, node("i")).len() > 1, "the arrow");
    assert_eq!(fills(&document, node("j")), [SURFACE]);
    assert_eq!(fills(&document, node("k")), [ACCENT, white]);
    // The text of a button in its default look is light.
    let style = document.style(node("a")).unwrap();
    assert_eq!(style.color, palette::TEXT);
}

/// The rectangles and colors of the borders of `node`'s box in the display
/// list.
fn border_items(document: &Document, node: NodeId) -> Vec<(crate::Rect, [u8; 4])> {
    document
        .display_list()
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Border {
                node: owner,
                rect,
                colors,
                ..
            } if owner.node() == node => Some((*rect, colors[0])),
            _ => None,
        })
        .collect()
}

#[test]
fn an_options_look_follows_its_disabled_attribute_and_its_selects() {
    let html = "<select id=s><option id=a>a</option><option id=b>b</option></select>";
    let mut document = new_document("", html, VIEWPORT);
    document.paint();
    let disabled = |document: &Document, name: &str| {
        let node = document.dom().element_by_id(name).unwrap();
        let look = document.style(node).unwrap().rare.control.as_ref();
        look.unwrap().disabled
    };
    let (s, b) = (id(document.dom(), "s"), id(document.dom(), "b"));
    document.dom_mut().set_attribute(b, "disabled", "").unwrap();
    document.paint();
    assert!(!disabled(&document, "a") && disabled(&document, "b"));
    document.dom_mut().set_attribute(s, "disabled", "").unwrap();
    document.paint();
    assert!(disabled(&document, "a") && disabled(&document, "b"));
}

#[test]
fn hover_press_and_visible_focus_show_in_the_default_look_as_in_a_fresh_build() {
    const HOVER: [u8; 4] = [0x36, 0x39, 0x3f, 255];
    const ACTIVE: [u8; 4] = [0x22, 0x23, 0x27, 255];
    let css = "#d { background-color: rgb(1, 2, 3) }";
    let html = "<button id=a>b</button><input id=b type=checkbox tabindex=0>\
         <button id=c disabled>b</button><button id=d>b</button>";
    let mut document = new_document(css, html, VIEWPORT);
    document.paint();
    let node = |document: &Document, name: &str| document.dom().element_by_id(name).unwrap();
    let (a, b, c, d) = ["a", "b", "c", "d"]
        .map(|name| node(&document, name))
        .into();
    let set = |document: &mut Document, node: NodeId, state: ElementState, on: bool| {
        document.dom_mut().set_state(node, state, on).unwrap();
        document.paint();
    };
    set(&mut document, a, ElementState::HOVER, true);
    assert_eq!(fills(&document, a), [HOVER]);
    set(&mut document, a, ElementState::ACTIVE, true);
    assert_eq!(fills(&document, a), [ACTIVE]);
    // A fresh build with the same states paints the same.
    let mut fresh = new_document(css, html, VIEWPORT);
    for state in [ElementState::HOVER, ElementState::ACTIVE] {
        let a = node(&fresh, "a");
        fresh.dom_mut().set_state(a, state, true).unwrap();
    }
    fresh.paint();
    assert_eq!(dump::display_list(&fresh), dump::display_list(&document));
    set(&mut document, a, ElementState::ACTIVE, false);
    set(&mut document, a, ElementState::HOVER, false);
    assert_eq!(fills(&document, a), [SURFACE]);
    // Disabled controls and those that dropped the look stay as they are.
    set(&mut document, c, ElementState::HOVER, true);
    assert_eq!(fills(&document, c), [SURFACE]);
    set(&mut document, d, ElementState::HOVER, true);
    assert_eq!(fills(&document, d), [[1, 2, 3, 255]]);
    // Focus from Rust shows: a ring of the accent color 2 px around the box.
    assert_eq!(border_items(&document, b).len(), 1);
    assert!(document.focus(b));
    document.paint();
    let borders = border_items(&document, b);
    let (frame, ring) = (borders[0], borders[1]);
    assert_eq!(ring.1, ACCENT);
    assert_eq!(
        (ring.0.x, ring.0.y, ring.0.width, ring.0.height),
        (
            frame.0.x - 2.0,
            frame.0.y - 2.0,
            frame.0.width + 4.0,
            frame.0.height + 4.0
        )
    );
    document.blur();
    document.paint();
    assert_eq!(border_items(&document, b).len(), 1);
}

#[test]
fn controls_stand_on_chromiums_baselines() {
    // The recorded tops: a text field and a button on their inner line, a
    // checkbox and range on their bottom border edge, a progress 0.2 em
    // below the baseline.
    let mut document = new_document(
        "body { margin: 0; font-family: Ahem } input, select, button { font-family: Ahem }",
        "<div><input id=a><button id=b>ab</button><input id=c type=checkbox>\
         <input id=d type=range><progress id=e></progress><select id=f><option>x</option></select>\
         <input id=g style=\"height: 30px\"></div>",
        Viewport {
            width: 1200.0,
            ..VIEWPORT
        },
    );
    document.lay_out();
    let top = |name: &str| {
        document
            .border_box(document.dom().element_by_id(name).unwrap())
            .unwrap()
            .y
    };
    let baseline = top("g") + 22.0;
    assert_eq!(top("a"), baseline - 14.0);
    assert_eq!(top("b"), baseline - 14.0);
    assert_eq!(top("c"), baseline - 13.0);
    assert_eq!(top("d"), baseline - 16.0);
    assert_eq!(top("e"), baseline + 3.1875 - 16.0);
    assert_eq!(top("f"), baseline - 13.0);
}

#[test]
fn author_backgrounds_and_borders_drop_the_look_of_buttons_fields_and_selects_only() {
    let mut document = new_document(
        ".x { background-color: rgb(1, 2, 3) } .y { border-radius: 2px }",
        "<button id=a class=x>b</button><input id=b class=y><input id=c class=x type=checkbox>\
         <button id=d style=\"appearance: none\">b</button>",
        VIEWPORT,
    );
    document.paint();
    let dom = document.dom();
    let node = |name: &str| dom.element_by_id(name).unwrap();
    assert_eq!(fills(&document, node("a")), [[1, 2, 3, 255]]);
    assert_eq!(fills(&document, node("b")), [[255, 255, 255, 255]]);
    assert_eq!(fills(&document, node("c")), [SURFACE]);
    assert_eq!(fills(&document, node("d")), [[239, 239, 239, 255]]);
    assert_eq!(
        document.style(node("a")).unwrap().color,
        crate::css::values::Color::BLACK
    );
}

#[test]
fn author_box_shadows_drop_the_look_of_fields_and_selects_and_background_repeat_of_none() {
    let mut document = new_document(
        ".s { box-shadow: 0 0 0 0 transparent } .r { background-repeat: no-repeat } \
         .p { background-position-x: 0% } .i { border-image-width: 1 }",
        "<button id=a class=s>b</button><input id=b class=s><select id=c class=s><option>o</option></select>\
         <input id=d class=r><button id=e class=p>b</button><select id=f class=i><option>o</option></select>",
        VIEWPORT,
    );
    document.update_styles();
    let dom = document.dom();
    let look = |name: &str| {
        let node = dom.element_by_id(name).unwrap();
        document
            .style(node)
            .unwrap()
            .rare
            .control
            .as_ref()
            .unwrap()
            .default_look
    };
    assert!(look("a"));
    assert!(!look("b"));
    assert!(!look("c"));
    assert!(look("d"));
    assert!(!look("e"));
    assert!(!look("f"));
}

#[test]
fn controls_take_chromiums_sizes() {
    let mut document = new_document(
        "body { margin: 0 } input, select, button { font-family: Ahem } div { margin: 4px 0 }",
        "<div><input id=a><input id=b size=5></div><div><select id=c><option>xx</option><option>xxxx</option></select>\
         <select id=d style=\"appearance: none\"><option>xx</option><option>xxxx</option></select></div>\
         <div><button id=e>ab</button><input id=f type=range><input id=g type=checkbox>\
         <input id=h type=checkbox style=\"appearance: none\"><progress id=i></progress></div>",
        VIEWPORT,
    );
    document.lay_out();
    let size = |name: &str| {
        let rect = document
            .border_box(document.dom().element_by_id(name).unwrap())
            .unwrap();
        (rect.width, rect.height)
    };
    assert_eq!(size("a"), (270.0, 20.0));
    assert_eq!(size("b"), (74.0, 20.0));
    assert_eq!(size("c"), (76.0, 18.0));
    assert_eq!(size("d"), (56.0, 17.0));
    assert_eq!(size("f"), (129.0, 16.0));
    assert_eq!(size("g"), (13.0, 13.0));
    assert_eq!(size("h"), (0.0, 0.0));
    assert_eq!(size("i"), (160.0, 16.0));
    let (width, height) = size("e");
    assert!(
        (width - 42.65625).abs() < 0.02 && height == 20.0,
        "{width} {height}"
    );
}
